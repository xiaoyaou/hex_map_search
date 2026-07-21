# AGENTS.md — Hex Map Connectivity Search

## 项目概述

基于 **Rust + Bevy 0.19** 的六边形地图可视化搜索模型程序。用于自定义绘制地图布局（包含己方城池、敌方城池、城池区域、山脉等阻塞物），并基于所选算法，将指定的己方城池与敌方城池作为连通目标，实现最优连通性搜索算法的搜索过程展示。

---

## 技术栈

| 技术 | 版本/说明 |
|------|-----------|
| Rust | edition 2024, resolver 2 |
| Bevy | 0.19（ECS 框架） |
| bevy_egui | 0.41（UI 面板） |
| serde / serde_json | 1.0（地图序列化） |

---

## 项目结构

```
src/
├── main.rs                 # 入口：模块声明 + 系统注册
├── hex/                    # 六边形坐标系统
│   ├── mod.rs              #   模块导出
│   └── coordinates.rs      #   HexCoord（轴向坐标）、HexGrid（网格管理）、get_boundary_hexes
├── map/                    # 地图数据模块
│   ├── mod.rs              #   模块导出
│   └── data.rs             #   CellType, MapCell, GameMap, GameMapResource, SaveData
├── city/                   # 城池管理模块
│   ├── mod.rs              #   模块导出
│   ├── manager.rs          #   CityOwner, City, CityManager, CityManagerResource
│   └── systems.rs          #   handle_hex_click, handle_delete_city
├── search/                 # 搜索算法模块
│   ├── mod.rs              #   模块导出
│   ├── interface.rs        #   SearchAlgorithm trait, SearchAlgorithmConfig, AlgorithmType, 工厂函数
│   ├── algorithm.rs        #   多源贪心搜索（MultiSourceGreedySearch）
│   ├── precise_search.rs   #   精准搜索（PreciseSearch，基于 DP + 并查集）
│   ├── union_find.rs       #   并查集（UnionFind<T>）
│   └── systems.rs          #   handle_search_step, handle_search_auto, handle_search_reset
├── render/                 # 渲染模块
│   ├── mod.rs              #   模块导出
│   ├── colors.rs           #   颜色常量定义
│   ├── hex_mesh.rs         #   六边形网格创建、HexEntity 组件、HighlightType 组件
│   ├── materials.rs        #   SharedMaterials 资源
│   └── systems.rs          #   render_map, update_*_render, cell_material, update_city_highlights
├── game/                   # 游戏状态与事件
│   ├── mod.rs              #   模块导出
│   ├── state.rs            #   GameMode，AppState 资源
│   ├── events.rs           #   所有自定义 Message 事件类型
│   └── systems.rs          #   setup, handle_switch_mode, handle_save_map, handle_load_map
├── ui/                     # 用户界面
│   ├── mod.rs              #   模块导出
│   └── systems.rs          #   DrawMode, UiState 资源, draw_ui
└── input/                  # 输入处理
    ├── mod.rs              #   模块导出
    └── systems.rs          #   mouse_click_to_hex, camera_control
```

---

## 架构设计

### 1. 核心设计模式

#### 策略模式（Strategy Pattern）— 搜索算法
搜索算法通过 `SearchAlgorithm` trait 实现可插拔设计：

```rust
pub trait SearchAlgorithm: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn step(&mut self) -> Option<ExpansionStep>;
    fn is_complete(&self) -> bool;
    fn is_success(&self) -> bool;
    fn visualization_state(&self) -> SearchVisualizationState;
    fn get_result(&self) -> Option<(Vec<ExpansionStep>, u32)>;
    fn get_cities(&self) -> &[City];
    fn reset(&mut self);
}
```

新增算法步骤：
1. 在 `interface.rs` 的 `AlgorithmType` 枚举中添加新成员
2. 在 `get_all_algorithm_types()` 中注册
3. 在 `get_algorithm_name()` / `get_algorithm_description()` 中添加名称和描述
4. 在 `create_search_algorithm()` 工厂函数中添加构造逻辑
5. 创建新的算法实现文件，实现 `SearchAlgorithm` trait

#### 消息驱动架构（Bevy 0.19 Message System）
所有用户交互均通过自定义 Message 事件传递，而非直接调用：

| 事件 | 触发场景 | 处理系统 |
|------|---------|---------|
| `HexClickEvent` | 鼠标点击六边形 | `handle_hex_click` |
| `SwitchModeEvent` | 绘制/搜索模式切换 | `handle_switch_mode` |
| `DeleteCityEvent` | 删除城池 | `handle_delete_city` |
| `SaveMapEvent` | 保存地图 | `handle_save_map` |
| `LoadMapEvent` | 加载地图 | `handle_load_map` |
| `SearchStepEvent` | 单步搜索 | `handle_search_step` |
| `SearchResetEvent` | 重置搜索 | `handle_search_reset` |

### 2. 资源（Resources）清单

| 资源 | 所在模块 | 职责 |
|------|---------|------|
| `AppState` | `game::state` | 全局配置（地图半径、城池距离、六边形大小）、游戏模式 |
| `GameMapResource` | `map::data` | 地图数据 + 六边形网格 |
| `CityManagerResource` | `city::manager` | 城池管理器 |
| `SearchResource` | `search::interface` | 搜索算法实例 + 自动搜索状态 |
| `UiState` | `ui::systems` | UI 状态（绘制模式、选中城池、算法选择、搜索参数） |
| `SharedMaterials` | `render::materials` | 共享材质句柄（用于 GPU 批处理） |

### 3. 组件（Components）清单

| 组件 | 所在模块 | 用途 |
|------|---------|------|
| `HexEntity` | `render::hex_mesh` | 将渲染实体与六边形坐标关联 |
| `HighlightType` | `render::hex_mesh` | 城池高亮类型（起始/目标） |

### 4. 数据流

```
用户鼠标点击 → mouse_click_to_hex → HexClickEvent
  ├─ 绘制模式 → handle_hex_click → 修改 GameMap + CityManager → update_single_cell_render
  └─ 搜索模式 → 更新 UiState（选择起始/目标城池）

模式切换 → SwitchModeEvent → handle_switch_mode
  └─ 初始化搜索：创建 SearchAlgorithm 实例 → 存入 SearchResource

搜索执行 → SearchStepEvent / 自动搜索定时器 → handle_search_step / handle_search_auto
  └─ search.step() → ExpansionStep → visualization_state → update_search_render
```

---

## 编码规范

### 命名约定

1. **避免与 Bevy 框架概念冲突**：不使用 `System` 后缀命名自定义类型，使用 `Manager` 等替代（如 `CityManager` 而非 `CitySystem`）。
2. **模块文件命名**：数据定义放在 `data.rs`，系统函数放在 `systems.rs`，模块接口放在 `mod.rs`。
3. **资源后缀**：Bevy Resource 类型以 `Resource` 结尾（如 `GameMapResource`、`CityManagerResource`）。
4. **事件命名**：事件以 `Event` 结尾，动词在前（如 `SwitchModeEvent`、`DeleteCityEvent`）。

### 代码组织

1. **所有功能必须放入对应子模块**，`main.rs` 仅包含模块导入和系统注册。
2. **原始代码逻辑和注释必须保留**，重构时不可随意删除或修改。
3. **模块职责单一**：每个模块只负责一个领域（hex 坐标、map 数据、city 管理、search 算法、render 渲染、game 状态、ui 界面、input 输入）。

### 注释规范

- 每个模块文件顶部必须有 `//!` 模块文档注释，描述模块用途和核心功能。
- 每个公开类型和函数必须有 `///` 文档注释。
- 关键算法逻辑必须有行内注释说明。

### 性能原则

- 优先使用简单、可维护的实现，不引入没有可测量收益的"优化"。
- 共享材质句柄（`SharedMaterials`）用于 GPU 批处理，避免为每个实体创建独立材质。
- 六边形网格在初始化时预计算所有有效坐标（`HexGrid.hexes`）。
- 渲染更新优先使用 `update_single_cell_render`（单地块）或 `update_cells_render`（批量），避免全量 `update_map_render`。

---

## 关键约束

### 硬性约束

1. **使用Bevy最新版API**：所有系统函数、资源、组件必须使用 Bevy 0.19 API，避免使用过时或弃用的 API。
2. **城池中心点不可删除或重置**（`GameMap.reset_cell` 和 `CityManager.remove_area_cell` 均保护中心点）。
3. **城池最小距离约束**：新建城池的中心必须与所有现有城池中心距离 >= `min_distance`（默认 5）。
4. **城池最大扩展半径**：城池区域不能超出 `max_expansion_radius`（默认 5）。

### 地形规则

- `CellType::Empty` — 可通行、可建造
- `CellType::Mountain` — 障碍物，不可通行，不可在城池中心上放置
- `CellType::CityCenter` — 城池中心，不可破坏
- `CellType::CityArea` — 城池区域，属于某一城池

### 城池扩展规则

扩展条件（必须全部满足）：
1. 目标坐标不在当前城池区域内
2. 目标坐标不是山脉
3. 目标坐标在最大扩展半径范围内
4. 目标坐标与当前城池区域相邻（至少有一个邻居在区域内）

默认扩展成本公式：`当前城池规模 × 10`（线性增长）

### 城池连通规则

1. 在任意己方城池之间，如果存在一条路径连接两个城池，路径所有地块都是己方地块，则认为这两个城池连通。
2. 在任意己方城池与任意敌方城池之间，如果存在一条路径连接两个城池，路径所有地块都是己方地块或敌方地块，且敌方地块只属于目标敌方城池，则认为这两个城池连通，即该己方城池可以出征攻击指定的敌方城池。

---

## 搜索算法

### 当前算法

| 算法 | 类型 | 特点 |
|------|------|------|
| 多源贪心搜索 | `MultiSourceGreedy` | 从多个玩家城池同时扩展，每次选成本最低的方向。贪心策略，速度快但不保证最优解。 |
| 精准搜索 | `PreciseSearch` | 基于扩张成本空间的 DP 搜索，用并查集验证连通性，保证全局最优解。状态空间较大时性能可能受限。 |

### 搜索可视化颜色映射

| 颜色 | 含义 |
|------|------|
| 浅绿 `COLOR_VISITED` | 已访问（已处理的地块） |
| 黄色 `COLOR_FRONTIER` | 前沿（待处理的候选地块） |
| 绿色 `COLOR_EXPANDED` | 已扩展（搜索过程中扩展的地块） |
| 亮黄 `COLOR_PATH` | 最终连通路径（搜索完成时） |
| 亮青 `COLOR_START_CITY` | 起始城池高亮（边界光晕） |
| 亮橙 `COLOR_TARGET_CITY` | 目标城池高亮（边界光晕） |

### 搜索关键数据结构

- `ExpansionStep`：单次扩展步骤（坐标、城池 ID、成本、累计成本）
- `SearchVisualizationState`：可视化状态（visited、frontier、expansions、initial_city_coords）
- `SearchAlgorithmConfig`：算法初始化配置（地图、城池列表、起始 ID、目标 ID）

---

## 系统注册顺序

系统按以下顺序在 `main.rs` 中注册（均为 `Update` 调度）：

1. `handle_hex_click` — 处理六边形点击
2. `handle_switch_mode` — 处理模式切换
3. `handle_delete_city` — 处理城池删除
4. `handle_save_map` — 处理地图保存
5. `handle_load_map` — 处理地图加载
6. `handle_search_step` — 处理单步搜索
7. `handle_search_auto` — 处理自动搜索
8. `handle_search_reset` — 处理搜索重置
9. `mouse_click_to_hex` — 鼠标点击坐标转换
10. `camera_control` — 相机控制
11. `update_city_highlights` — 城池高亮更新

UI 渲染系统 `draw_ui` 在 `EguiPrimaryContextPass` 中运行。

---

## 地图序列化

地图保存为 `map_save.json`（项目根目录），使用 `SaveData` 结构：

```rust
struct SaveData {
    map_radius: i32,
    min_city_distance: i32,
    max_expansion_radius: i32,
    cells: Vec<(HexCoord, CellType, Option<u32>)>,
    cities: Vec<CitySaveData>,
}
```

---

## 开发指南

### 添加新功能模块

1. 在 `src/` 下创建新目录，包含 `mod.rs` 和功能文件
2. 在 `main.rs` 中添加 `mod xxx;` 声明
3. 如需注册系统，在 `main.rs` 的 `add_systems` 中添加

### 添加新事件

1. 在 `game/events.rs` 中定义新的 `#[derive(Message)]` 结构体
2. 在 `main.rs` 中调用 `.add_message::<NewEvent>()` 注册
3. 在对应的系统函数中通过 `MessageReader<NewEvent>` 读取

### 修改渲染颜色

在 `render/colors.rs` 中修改颜色常量，所有引用自动生效（因为使用 `SharedMaterials` 统一管理材质句柄）。

### 调试

- 使用 `info!()` / `warn!()` / `error!()` 宏输出日志
- 关键操作点（城池创建、搜索步骤、模式切换）已有日志输出
- 窗口标题：`Hex Map Connectivity Search`
- 默认分辨率：1280×720