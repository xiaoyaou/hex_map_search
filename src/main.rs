//! # 六边形地图城市连通性搜索可视化程序
//!
//! 这是一个基于 Bevy 0.19 的六边形地图编辑器和搜索算法可视化工具。
//! 主要功能包括：
//! - 六边形地图渲染和交互
//! - 城池和山脉的放置与编辑
//! - 城池区域扩展
//! - 可插拔的搜索算法接口
//! - 搜索过程可视化
//!
//! ## 项目结构
//! - `hex/` - 六边形坐标系统（轴向坐标）
//! - `map/` - 地图数据结构
//! - `city/` - 城池系统（城池管理、扩展逻辑）
//! - `search/` - 搜索算法（接口定义 + 实现）
//! - `render/` - 渲染模块（网格创建、颜色定义）
//! - `game/` - 游戏状态和事件定义

use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::MouseWheel;
use bevy::input::ButtonInput;
use bevy::mesh::Mesh2d;
use bevy::prelude::*;
use bevy::window::WindowResolution;
use bevy::render::mesh::Indices;
use bevy::render::mesh::Mesh;
use bevy::render::render_resource::PrimitiveTopology;
use bevy::sprite_render::{ColorMaterial, MeshMaterial2d};
use bevy_egui::{egui, EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;

mod city;
mod game;
mod hex;
mod map;
mod render;
mod search;

use city::system::{City, CityOwner, CitySystem};
use game::state::{AppState, GameMode};
use hex::coordinates::{HexCoord, HexGrid};
use map::data::{CellType, GameMap};
use render::colors::{
    COLOR_EMPTY, COLOR_ENEMY_CITY_AREA, COLOR_ENEMY_CITY_CENTER, COLOR_EXPANDED,
    COLOR_FRONTIER, COLOR_MOUNTAIN, COLOR_OUTLINE, COLOR_PATH, COLOR_PLAYER_CITY_AREA, COLOR_PLAYER_CITY_CENTER, COLOR_START_CITY, COLOR_TARGET_CITY, COLOR_VISITED,
};
use render::hex_mesh::{create_hex_mesh, create_hex_outline_mesh};

/// 地图资源 - 存储游戏地图和六边形网格信息
#[derive(Resource)]
pub struct GameMapResource {
    /// 游戏地图数据（地块类型、城池归属）
    pub map: GameMap,
    /// 六边形网格（坐标转换、遍历）
    pub grid: HexGrid,
}

/// 城池系统资源 - 管理所有城池数据
#[derive(Resource)]
pub struct CitySystemResource {
    pub system: CitySystem,
}

/// 搜索资源 - 管理搜索算法状态
#[derive(Resource, Default)]
pub struct SearchResource {
    /// 当前搜索算法实例（可插拔）
    pub search: Option<Box<dyn search::interface::SearchAlgorithm>>,
    /// 是否启用自动搜索
    pub auto_search: bool,
    /// 上次搜索步骤的时间戳
    pub last_step_time: f32,
}

/// UI 状态资源 - 存储用户界面相关状态
#[derive(Resource, Default, Clone)]
pub struct UiState {
    /// 当前绘制模式
    pub draw_mode: DrawMode,
    /// 当前选中的城池 ID
    pub selected_city_id: Option<u32>,
    /// 当前选择的搜索算法类型
    pub selected_algorithm: search::interface::AlgorithmType,
    /// 搜索速度倍率 (0.1x - 2.0x)
    pub search_speed: f32,
    /// 是否显示搜索结果
    pub show_search_result: bool,
    /// 搜索总成本
    pub search_cost: u32,
    /// 搜索是否成功
    pub search_success: bool,
    /// 搜索起始城池 ID（玩家城池）
    pub search_start_city_id: Option<u32>,
    /// 搜索目标城池 ID（敌方城池）
    pub search_target_city_id: Option<u32>,
}

/// 绘制模式枚举 - 定义用户在地图上可以执行的编辑操作
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawMode {
    /// 添加玩家城池
    #[default]
    AddPlayerCity,
    /// 添加敌方城池
    AddEnemyCity,
    /// 添加山脉（障碍物）
    AddMountain,
    /// 扩展选中城池的区域
    ExpandCityArea,
    /// 重置地块为空白
    ResetCell,
}

/// 城池高亮类型枚举
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash)]
enum HighlightType {
    StartCity,
    TargetCity,
}

/// 六边形实体组件 - 将游戏实体与六边形坐标关联
#[derive(Component)]
struct HexEntity {
    coord: HexCoord,
}

/// 六边形点击事件 - 当用户点击地图上的六边形时触发
#[derive(Message)]
struct HexClickEvent {
    /// 点击的六边形坐标
    coord: HexCoord,
    /// 该坐标是否属于城池（中心或区域）
    is_city: bool,
}

/// 模式切换事件 - 在绘制模式和搜索模式之间切换
#[derive(Message)]
struct SwitchModeEvent {
    /// true: 切换到搜索模式, false: 切换到绘制模式
    to_search: bool,
}

/// 删除城池事件 - 删除指定 ID 的城池
#[derive(Message)]
struct DeleteCityEvent {
    city_id: u32,
}

/// 保存地图事件 - 将当前地图状态保存到文件
#[derive(Message)]
struct SaveMapEvent;

/// 加载地图事件 - 从文件加载地图状态
#[derive(Message)]
struct LoadMapEvent;

/// 搜索步骤事件 - 执行一次搜索步骤
#[derive(Message)]
struct SearchStepEvent;

/// 搜索重置事件 - 重置搜索状态
#[derive(Message)]
struct SearchResetEvent;

#[derive(Serialize, Deserialize)]
struct SaveData {
    map_radius: i32,
    min_city_distance: i32,
    max_expansion_radius: i32,
    cells: Vec<(HexCoord, CellType, Option<u32>)>,
    cities: Vec<CitySaveData>,
}

#[derive(Serialize, Deserialize)]
struct CitySaveData {
    id: u32,
    owner: CityOwner,
    center: HexCoord,
    area: Vec<HexCoord>,
    max_expansion_radius: i32,
}

/// 程序入口 - 初始化 Bevy 应用并配置系统
fn main() {
    App::new()
        // 窗口配置：标题和分辨率
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Hex Map Connectivity Search".to_string(),
                resolution: WindowResolution::new(1280, 720),
                ..default()
            }),
            ..default()
        }))
        // 添加 Egui UI 插件
        .add_plugins(EguiPlugin::default())
        // 初始化游戏状态资源
        .init_resource::<AppState>()
        .init_resource::<UiState>()
        .init_resource::<SearchResource>()
        // 注册自定义消息类型（Bevy 0.19 消息系统）
        .add_message::<SwitchModeEvent>()
        .add_message::<DeleteCityEvent>()
        .add_message::<SaveMapEvent>()
        .add_message::<LoadMapEvent>()
        .add_message::<SearchStepEvent>()
        .add_message::<SearchResetEvent>()
        .add_message::<HexClickEvent>()
        // 启动系统：初始化地图和相机
        .add_systems(Startup, setup)
        // 更新系统：处理用户交互和游戏逻辑
        .add_systems(
            Update,
            (
                handle_hex_click,       // 处理六边形点击事件
                handle_switch_mode,     // 处理模式切换
                handle_delete_city,     // 处理城池删除
                handle_save_map,        // 处理地图保存
                handle_load_map,        // 处理地图加载
                handle_search_step,     // 处理单步搜索
                handle_search_auto,     // 处理自动搜索
                handle_search_reset,    // 处理搜索重置
                mouse_click_to_hex,     // 鼠标点击转换为六边形坐标
                camera_control,         // 相机控制（拖动、缩放）
                update_city_highlights, // 更新城池高亮（边界光晕）
            ),
        )
        // UI 渲染系统：必须在 EguiPrimaryContextPass 中运行以确保字体初始化
        .add_systems(EguiPrimaryContextPass, draw_ui)
        .run();
}



/// 启动系统 - 初始化地图数据、城池系统和渲染
/// 
/// 创建六边形网格、游戏地图和城池系统，并将其作为资源插入到 Bevy ECS 中。
/// 同时创建相机和渲染所有六边形地块。
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    app_state: Res<AppState>,
) {
    // 创建六边形网格（用于坐标转换和遍历）
    let grid = HexGrid::new(app_state.map_radius(), app_state.hex_size());
    // 创建游戏地图（存储地块类型和城池归属）
    let map = GameMap::new(app_state.map_radius());
    // 创建城池系统（管理城池数据和扩展逻辑）
    let city_system = CitySystem::new(app_state.min_city_distance());

    // 将资源插入 Bevy ECS
    commands.insert_resource(GameMapResource { map: map.clone(), grid: grid.clone() });
    commands.insert_resource(CitySystemResource { system: city_system });

    // 创建 2D 相机（Bevy 0.19 使用 Camera2d 而非 Camera2dBundle）
    commands.spawn(Camera2d);

    // 渲染所有六边形地块
    render_map(&mut commands, &mut meshes, &mut materials, &map, &grid, app_state.hex_size());
}

/// 渲染地图 - 创建所有六边形地块的渲染实体
/// 
/// 为地图中的每个六边形坐标创建两个实体：
/// 1. 六边形填充实体（存储六边形坐标组件，用于后续颜色更新）
/// 2. 六边形轮廓实体（在填充之上，增加视觉清晰度）
/// 
/// **性能优化**：所有地块共享同一个 mesh（通过 clone），避免重复创建网格数据。
fn render_map(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    map: &GameMap,
    grid: &HexGrid,
    hex_size: f32,
) {
    // 创建共享的六边形网格和轮廓网格（所有地块共享）
    let hex_mesh = meshes.add(create_hex_mesh(hex_size));
    let outline_mesh = meshes.add(create_hex_outline_mesh(hex_size * 0.98));
    let outline_material = materials.add(ColorMaterial::from(COLOR_OUTLINE));

    // 遍历所有六边形坐标并创建渲染实体
    for coord in grid.hexes() {
        let (x, y) = coord.to_pixel(hex_size);

        // 六边形填充实体（z=0.0，底层）
        commands.spawn((
            Mesh2d(hex_mesh.clone()),
            MeshMaterial2d(materials.add(ColorMaterial::from(COLOR_EMPTY))),
            Transform::from_xyz(x, y, 0.0),
            HexEntity { coord: *coord },  // 关联六边形坐标，用于后续查询
        ));

        // 六边形轮廓实体（z=0.01，在填充之上）
        commands.spawn((
            Mesh2d(outline_mesh.clone()),
            MeshMaterial2d(outline_material.clone()),
            Transform::from_xyz(x, y, 0.01),
        ));
    }
}

/// 处理六边形点击事件 - 根据当前绘制模式执行相应操作
/// 
/// **交互逻辑优先级**：
/// 1. 点击城池中心：始终选中城池，跳过模式操作
/// 2. 点击城池区域：
///    - 非 ResetCell 模式：选中城池，跳过模式操作
///    - ResetCell 模式：不选中，执行重置操作
/// 3. 点击空白/山脉地块：根据当前绘制模式执行编辑操作
fn handle_hex_click(
    mut reader: MessageReader<HexClickEvent>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    app_state: Res<AppState>,
    mut ui_state: ResMut<UiState>,
    mut map_resource: ResMut<GameMapResource>,
    mut city_system_resource: ResMut<CitySystemResource>,
    query: Query<(&HexEntity, &MeshMaterial2d<ColorMaterial>)>,
) {
    // 只有在绘制模式下才处理点击
    if !app_state.is_drawing_mode() {
        return;
    }

    for event in reader.read() {
        // 点击城池时的处理逻辑
        if event.is_city {
            // 点击城池中心：始终选中，跳过模式操作
            if let Some(city) = city_system_resource.system.get_city_at(&event.coord) {
                info!("点击城池中心: coord={:?}, city_id={}", event.coord, city.id);
                ui_state.selected_city_id = Some(city.id);
                continue;
            }
            // 点击城池区域：非 ResetCell 模式下选中，ResetCell 模式下继续执行重置
            else if let Some(city) = city_system_resource.system.get_city_at_area(&event.coord) {
                if ui_state.draw_mode != DrawMode::ResetCell {
                    info!("点击城池区域: coord={:?}, city_id={}", event.coord, city.id);
                    ui_state.selected_city_id = Some(city.id);
                    continue;
                }
            }
        }

        // 根据当前绘制模式执行相应的编辑操作
        match ui_state.draw_mode {
            // 添加玩家城池：检查距离限制后创建城池中心
            DrawMode::AddPlayerCity => {
                if let Some(city_id) = city_system_resource.system.add_city(
                    CityOwner::Player,
                    event.coord,
                    app_state.max_expansion_radius(),
                ) {
                    info!("添加玩家城池: coord={:?}, city_id={}", event.coord, city_id);
                    map_resource.map.set_cell_type(&event.coord, CellType::CityCenter);
                    map_resource.map.set_city_id(&event.coord, Some(city_id));
                    // 仅更新被修改的地块（性能优化）
                    update_single_cell_render(&query, &mut materials, &event.coord, &map_resource.map, &city_system_resource.system);
                } else {
                    warn!("添加玩家城池失败(距离不足): coord={:?}", event.coord);
                }
            }
            // 添加敌方城池：逻辑同上
            DrawMode::AddEnemyCity => {
                if let Some(city_id) = city_system_resource.system.add_city(
                    CityOwner::Enemy,
                    event.coord,
                    app_state.max_expansion_radius(),
                ) {
                    info!("添加敌方城池: coord={:?}, city_id={}", event.coord, city_id);
                    map_resource.map.set_cell_type(&event.coord, CellType::CityCenter);
                    map_resource.map.set_city_id(&event.coord, Some(city_id));
                    update_single_cell_render(&query, &mut materials, &event.coord, &map_resource.map, &city_system_resource.system);
                } else {
                    warn!("添加敌方城池失败(距离不足): coord={:?}", event.coord);
                }
            }
            // 添加山脉：不能在城池中心添加
            DrawMode::AddMountain => {
                if !map_resource.map.is_city_center(&event.coord) {
                    info!("添加山脉: coord={:?}", event.coord);
                    map_resource.map.set_mountain(&event.coord, true);
                    update_single_cell_render(&query, &mut materials, &event.coord, &map_resource.map, &city_system_resource.system);
                } else {
                    warn!("无法在城池中心添加山脉: coord={:?}", event.coord);
                }
            }
            // 扩展城池区域：需要先选中城池，且目标地块必须与城池区域相邻
            DrawMode::ExpandCityArea => {
                if let Some(city_id) = ui_state.selected_city_id {
                    if let Some(city) = city_system_resource.system.get_city_mut(city_id) {
                        if city.can_expand_to(&event.coord, &map_resource.map) {
                            info!("扩展城池区域: city_id={}, coord={:?}, cost={}", city_id, event.coord, city.expansion_cost());
                            city.expand_to(&event.coord);
                            map_resource.map.set_cell_type(&event.coord, CellType::CityArea);
                            map_resource.map.set_city_id(&event.coord, Some(city_id));
                            update_single_cell_render(&query, &mut materials, &event.coord, &map_resource.map, &city_system_resource.system);
                        } else {
                            warn!("扩展城池区域失败: city_id={}, coord={:?}", city_id, event.coord);
                        }
                    }
                } else {
                    warn!("未选中城池，无法扩展区域");
                }
            }
            // 重置地块：清除所有地块类型（山脉、城池区域），保留城池中心点
            DrawMode::ResetCell => {
                info!("重置地块: coord={:?}", event.coord);
                city_system_resource.system.remove_area_cell(&event.coord);
                map_resource.map.reset_cell(&event.coord);
                update_single_cell_render(&query, &mut materials, &event.coord, &map_resource.map, &city_system_resource.system);
            }
        }
    }
}

/// 获取地块颜色 - 根据地块类型和城池归属返回对应的渲染颜色
/// 
/// 颜色映射规则：
/// - Empty（空白）：COLOR_EMPTY
/// - Mountain（山脉）：COLOR_MOUNTAIN
/// - CityCenter（城池中心）：根据所有者返回玩家/敌方城池中心颜色
/// - CityArea（城池区域）：根据所有者返回玩家/敌方城池区域颜色
fn cell_color(coord: &HexCoord, map: &GameMap, city_system: &CitySystem) -> Color {
    match map.get_cell(coord) {
        Some(cell) => match cell.cell_type {
            CellType::Empty => COLOR_EMPTY,
            CellType::Mountain => COLOR_MOUNTAIN,
            CellType::CityCenter => {
                // 根据城池 ID 查询所有者，返回对应的城池中心颜色
                if let Some(city_id) = cell.city_id {
                    if let Some(city) = city_system.get_city(city_id) {
                        if city.owner == CityOwner::Player {
                            COLOR_PLAYER_CITY_CENTER
                        } else {
                            COLOR_ENEMY_CITY_CENTER
                        }
                    } else {
                        COLOR_EMPTY
                    }
                } else {
                    COLOR_EMPTY
                }
            }
            CellType::CityArea => {
                // 根据城池 ID 查询所有者，返回对应的城池区域颜色
                if let Some(city_id) = cell.city_id {
                    if let Some(city) = city_system.get_city(city_id) {
                        if city.owner == CityOwner::Player {
                            COLOR_PLAYER_CITY_AREA
                        } else {
                            COLOR_ENEMY_CITY_AREA
                        }
                    } else {
                        COLOR_EMPTY
                    }
                } else {
                    COLOR_EMPTY
                }
            }
        },
        None => COLOR_EMPTY,
    }
}

/// 更新单个地块的渲染颜色 - 性能优化的核心函数
/// 
/// **性能关键点**：
/// 1. 使用 `query.iter()` 而非 `iter_mut()`，避免标记 MeshMaterial2d 组件为已更改
/// 2. 先用 `materials.get()` 读取当前颜色，只有颜色变化时才调用 `get_mut()`
/// 3. 找到目标地块后立即返回，不遍历所有实体
fn update_single_cell_render(
    query: &Query<(&HexEntity, &MeshMaterial2d<ColorMaterial>)>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    coord: &HexCoord,
    map: &GameMap,
    city_system: &CitySystem,
) {
    for (hex_entity, material_component) in query.iter() {
        if &hex_entity.coord != coord {
            continue;
        }
        let color = cell_color(coord, map, city_system);
        // 颜色变化检查：避免不必要的 GPU 资源更新
        if let Some(material) = materials.get(&material_component.0) {
            if material.color != color {
                if let Some(mut material) = materials.get_mut(&material_component.0) {
                    material.color = color;
                }
            }
        }
        return;  // 找到目标后立即返回
    }
}

/// 批量更新多个地块的渲染颜色
/// 
/// 使用 HashSet 优化查找，只更新指定的坐标集合。
/// 适用于删除城池等需要更新多个地块的场景。
fn update_cells_render(
    query: &Query<(&HexEntity, &MeshMaterial2d<ColorMaterial>)>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    coords: &[HexCoord],
    map: &GameMap,
    city_system: &CitySystem,
) {
    let mut remaining: std::collections::HashSet<&HexCoord> = coords.iter().collect();
    for (hex_entity, material_component) in query.iter() {
        if remaining.is_empty() {
            break;
        }
        if !remaining.contains(&hex_entity.coord) {
            continue;
        }
        let color = cell_color(&hex_entity.coord, map, city_system);
        if let Some(material) = materials.get(&material_component.0) {
            if material.color != color {
                if let Some(mut material) = materials.get_mut(&material_component.0) {
                    material.color = color;
                }
            }
        }
        remaining.remove(&hex_entity.coord);
    }
}

/// 全量更新地图渲染（性能开销大，仅在必要时使用）
/// 
/// 遍历所有地块并更新颜色，适用于搜索重置等需要恢复完整地图状态的场景。
/// **注意**：尽可能使用 `update_single_cell_render` 或 `update_cells_render` 替代。
fn update_map_render(
    query: &Query<(&HexEntity, &MeshMaterial2d<ColorMaterial>)>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    map: &GameMap,
    city_system: &CitySystem,
) {
    for (hex_entity, material_component) in query.iter() {
        let color = cell_color(&hex_entity.coord, map, city_system);
        if let Some(material) = materials.get(&material_component.0) {
            if material.color != color {
                if let Some(mut material) = materials.get_mut(&material_component.0) {
                    material.color = color;
                }
            }
        }
    }
}

/// 处理模式切换事件 - 在绘制模式和搜索模式之间切换
/// 
/// **切换到搜索模式**：
/// 1. 收集所有玩家城池和敌方城池
/// 2. 使用工厂函数创建选中的搜索算法（可插拔设计）
/// 3. 需要至少一个玩家城池和一个敌方城池才能初始化
/// 
/// **切换到绘制模式**：
/// 1. 清除搜索状态
/// 2. 停止自动搜索
fn handle_switch_mode(
    mut reader: MessageReader<SwitchModeEvent>,
    mut app_state: ResMut<AppState>,
    city_system_resource: Res<CitySystemResource>,
    map_resource: Res<GameMapResource>,
    ui_state: Res<UiState>,
    mut search_resource: ResMut<SearchResource>,
) {
    for event in reader.read() {
        if event.to_search {
            info!("切换到搜索模式");
            app_state.set_mode(GameMode::Search);
            
            // 收集所有城池数据
            let cities: Vec<City> = city_system_resource.system.cities().values().cloned().collect();
            
            // 获取用户选择的起始城池和目标城池
            let start_city_id = ui_state.search_start_city_id;
            let target_city_id = ui_state.search_target_city_id;
            
            // 如果用户没有选择，则自动选择第一个玩家城池和第一个敌方城池
            let start_city_id = start_city_id.or_else(|| {
                cities.iter().find(|c| c.owner == CityOwner::Player).map(|c| c.id)
            });
            let target_city_id = target_city_id.or_else(|| {
                cities.iter().find(|c| c.owner == CityOwner::Enemy).map(|c| c.id)
            });
            
            // 使用工厂函数创建搜索算法（可插拔设计）
            if let (Some(start_id), Some(target_id)) = (start_city_id, target_city_id) {
                let algo_name = search::interface::get_algorithm_name(ui_state.selected_algorithm);
                info!("初始化搜索: 算法={}, 起始城池={}, 目标城池={}", algo_name, start_id, target_id);
                
                let config = search::interface::SearchAlgorithmConfig {
                    map: map_resource.map.clone(),
                    cities,
                    start_city_ids: vec![start_id],
                    target_city_id: target_id,
                };
                
                if let Some(search) = search::interface::create_search_algorithm(ui_state.selected_algorithm, config) {
                    search_resource.search = Some(search);
                } else {
                    warn!("搜索初始化失败: 无法创建算法实例");
                }
            } else {
                warn!("搜索初始化失败: 未选择或不存在起始城池={:?}, 目标城池={:?}", start_city_id, target_city_id);
            }
        } else {
            info!("切换到绘制模式");
            app_state.set_mode(GameMode::Drawing);
            search_resource.search = None;
            search_resource.auto_search = false;
        }
    }
}

/// 处理删除城池事件 - 删除指定城池及其所有区域
/// 
/// 删除流程：
/// 1. 获取城池的所有区域坐标
/// 2. 从城池系统中移除城池
/// 3. 重置所有区域地块为空白
/// 4. 批量更新受影响地块的渲染
fn handle_delete_city(
    mut reader: MessageReader<DeleteCityEvent>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut city_system_resource: ResMut<CitySystemResource>,
    mut map_resource: ResMut<GameMapResource>,
    query: Query<(&HexEntity, &MeshMaterial2d<ColorMaterial>)>,
) {
    for event in reader.read() {
        info!("删除城池: city_id={}", event.city_id);
        // 获取城池的所有区域坐标（用于后续渲染更新）
        let area_coords: Vec<HexCoord> = city_system_resource.system
            .get_city(event.city_id)
            .map(|c| c.area.iter().cloned().collect())
            .unwrap_or_default();
        // 从城池系统中移除城池
        city_system_resource.system.remove_city(event.city_id);
        // 重置所有区域地块为空白
        for coord in &area_coords {
            map_resource.map.reset_cell(coord);
        }
        // 批量更新受影响地块的渲染
        update_cells_render(&query, &mut materials, &area_coords, &map_resource.map, &city_system_resource.system);
    }
}

/// 处理保存地图事件 - 将当前地图状态序列化并保存到文件
/// 
/// 保存的数据包括：
/// - 地图半径和配置参数（最小城池距离、最大扩展半径）
/// - 所有地块的类型和城池归属
/// - 所有城池的完整数据（中心坐标、区域、所有者）
/// 
/// 保存文件：map_save.json
fn handle_save_map(
    mut reader: MessageReader<SaveMapEvent>,
    map_resource: Res<GameMapResource>,
    city_system_resource: Res<CitySystemResource>,
) {
    for _ in reader.read() {
        // 收集所有地块数据
        let mut cells = Vec::new();
        for (coord, cell) in map_resource.map.cells() {
            cells.push((*coord, cell.cell_type, cell.city_id));
        }

        // 收集所有城池数据
        let mut cities = Vec::new();
        for city in city_system_resource.system.cities().values() {
            cities.push(CitySaveData {
                id: city.id,
                owner: city.owner,
                center: city.center,
                area: city.area.iter().cloned().collect(),
                max_expansion_radius: city.max_expansion_radius,
            });
        }

        // 构建保存数据结构
        let save_data = SaveData {
            map_radius: map_resource.map.radius(),
            min_city_distance: city_system_resource.system.min_distance,
            max_expansion_radius: city_system_resource.system.cities().values().next().map_or(5, |c| c.max_expansion_radius),
            cells,
            cities,
        };

        // 序列化并写入文件
        if let Ok(json) = serde_json::to_string(&save_data) {
            if let Err(e) = fs::write("map_save.json", json) {
                error!("保存地图失败: {}", e);
            } else {
                info!("保存地图成功: 城池数={}", save_data.cities.len());
            }
        }
    }
}

/// 处理加载地图事件 - 从文件反序列化地图状态并重建渲染
/// 
/// 加载流程：
/// 1. 读取 map_save.json 文件
/// 2. 反序列化保存数据
/// 3. 更新应用配置（地图半径、最小距离、最大扩展半径）
/// 4. 重建地图和城池系统数据
/// 5. 销毁所有旧的六边形实体
/// 6. 重新渲染地图
fn handle_load_map(
    mut reader: MessageReader<LoadMapEvent>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut app_state: ResMut<AppState>,
    mut map_resource: ResMut<GameMapResource>,
    mut city_system_resource: ResMut<CitySystemResource>,
    hex_query: Query<Entity, With<HexEntity>>,
) {
    for _ in reader.read() {
        if let Ok(json) = fs::read_to_string("map_save.json") {
            if let Ok(save_data) = serde_json::from_str::<SaveData>(&json) {
                info!("加载地图: 半径={}, 城池数={}", save_data.map_radius, save_data.cities.len());
                // 更新应用配置参数
                app_state.set_map_radius(save_data.map_radius);
                app_state.set_min_city_distance(save_data.min_city_distance);
                app_state.set_max_expansion_radius(save_data.max_expansion_radius);

                // 重建地图数据
                let mut map = GameMap::new(save_data.map_radius);
                for (coord, cell_type, city_id) in &save_data.cells {
                    map.set_cell_type(coord, *cell_type);
                    map.set_city_id(coord, *city_id);
                }

                // 重建城池系统数据
                let mut city_system = CitySystem::new(save_data.min_city_distance);
                for city_data in &save_data.cities {
                    let mut city = City::new(city_data.id, city_data.owner, city_data.center, city_data.max_expansion_radius);
                    city.area = city_data.area.iter().cloned().collect();
                    city_system.cities_mut().insert(city.id, city);
                }

                // 更新资源
                map_resource.map = map;
                map_resource.grid = HexGrid::new(save_data.map_radius, app_state.hex_size());
                city_system_resource.system = city_system;

                // 销毁所有旧的六边形实体
                for entity in hex_query.iter() {
                    commands.entity(entity).despawn();
                }

                // 重新渲染地图
                render_map(&mut commands, &mut meshes, &mut materials, &map_resource.map, &map_resource.grid, app_state.hex_size());
            } else {
                error!("加载地图失败: JSON解析错误");
            }
        } else {
            error!("加载地图失败: 无法读取文件 map_save.json");
        }
    }
}

fn handle_search_step(
    mut reader: MessageReader<SearchStepEvent>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut search_resource: ResMut<SearchResource>,
    mut ui_state: ResMut<UiState>,
    map_resource: Res<GameMapResource>,
    city_system_resource: Res<CitySystemResource>,
    query: Query<(&HexEntity, &MeshMaterial2d<ColorMaterial>)>,
) {
    for _ in reader.read() {
        if let Some(search) = &mut search_resource.search {
            if let Some(_step) = search.step() {
                let vis_state = search.visualization_state();
                info!("搜索步骤: 总成本={}, 扩展数={}", vis_state.total_cost, vis_state.expansions.len());
                update_search_render(&query, &mut materials, &vis_state, &map_resource.map, &city_system_resource.system);
                ui_state.search_cost = vis_state.total_cost;
                
                if search.is_complete() {
                    let success = search.is_success();
                    info!("搜索完成: 成功={}, 总成本={}", success, vis_state.total_cost);
                    ui_state.show_search_result = true;
                    ui_state.search_success = success;
                    search_resource.auto_search = false;
                }
            }
        }
    }
}

fn handle_search_auto(
    time: Res<Time>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut search_resource: ResMut<SearchResource>,
    mut ui_state: ResMut<UiState>,
    map_resource: Res<GameMapResource>,
    city_system_resource: Res<CitySystemResource>,
    query: Query<(&HexEntity, &MeshMaterial2d<ColorMaterial>)>,
) {
    if !search_resource.auto_search {
        return;
    }

    search_resource.last_step_time += time.delta_secs();
    let step_interval = 0.5 / ui_state.search_speed;

    if search_resource.last_step_time >= step_interval {
        search_resource.last_step_time = 0.0;

        if let Some(search) = &mut search_resource.search {
            if let Some(_step) = search.step() {
                let vis_state = search.visualization_state();
                update_search_render(&query, &mut materials, &vis_state, &map_resource.map, &city_system_resource.system);
                
                if search.is_complete() {
                    ui_state.show_search_result = true;
                    ui_state.search_success = search.is_success();
                    ui_state.search_cost = vis_state.total_cost;
                    search_resource.auto_search = false;
                }
            } else {
                search_resource.auto_search = false;
            }
        } else {
            search_resource.auto_search = false;
        }
    }
}

fn update_search_render(
    query: &Query<(&HexEntity, &MeshMaterial2d<ColorMaterial>)>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    state: &search::interface::SearchVisualizationState,
    map: &GameMap,
    city_system: &CitySystem,
) {
    use std::collections::HashSet;
    let expansion_coords: HashSet<&HexCoord> = state.expansions.iter().map(|e| &e.coord).collect();

    for (hex_entity, material_component) in query.iter() {
        let coord = &hex_entity.coord;

        let color = if state.initial_city_coords.contains(coord) {
            cell_color(coord, map, city_system)
        } else if state.is_complete && expansion_coords.contains(coord) {
            COLOR_PATH
        } else if expansion_coords.contains(coord) {
            COLOR_EXPANDED
        } else if state.frontier.contains(coord) {
            COLOR_FRONTIER
        } else if state.visited.contains(coord) {
            COLOR_VISITED
        } else {
            cell_color(coord, map, city_system)
        };

        if let Some(material) = materials.get(&material_component.0) {
            if material.color != color {
                if let Some(mut material) = materials.get_mut(&material_component.0) {
                    material.color = color;
                }
            }
        }
    }
}

fn update_city_highlights(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    app_state: Res<AppState>,
    ui_state: Res<UiState>,
    city_system_resource: Res<CitySystemResource>,
    map_resource: Res<GameMapResource>,
    existing_highlights: Query<(Entity, &HighlightType)>,
) {
    if !app_state.is_search_mode() {
        for (entity, _) in existing_highlights.iter() {
            commands.entity(entity).despawn();
        }
        return;
    }

    let hex_size = app_state.hex_size();
    
    let mut current_highlights = std::collections::HashMap::new();
    
    if let Some(start_id) = ui_state.search_start_city_id {
        if let Some(city) = city_system_resource.system.get_city(start_id) {
            current_highlights.insert(city.center, HighlightType::StartCity);
        }
    }
    
    if let Some(target_id) = ui_state.search_target_city_id {
        if let Some(city) = city_system_resource.system.get_city(target_id) {
            current_highlights.insert(city.center, HighlightType::TargetCity);
        }
    }
    
    for (entity, _) in existing_highlights.iter() {
        commands.entity(entity).despawn();
    }
    
    for (coord, highlight_type) in current_highlights.iter() {
        let (x, y) = coord.to_pixel(hex_size);
        
        let color = match highlight_type {
            HighlightType::StartCity => COLOR_START_CITY,
            HighlightType::TargetCity => COLOR_TARGET_CITY,
        };
        
        let glow_mesh = meshes.add(create_hex_outline_mesh(hex_size * 1.1));
        let glow_material = materials.add(ColorMaterial::from(color));
        
        commands.spawn((
            Mesh2d(glow_mesh),
            MeshMaterial2d(glow_material),
            Transform::from_xyz(x, y, 0.05),
            *highlight_type,
        ));
    }
}

fn handle_search_reset(
    mut reader: MessageReader<SearchResetEvent>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut search_resource: ResMut<SearchResource>,
    mut ui_state: ResMut<UiState>,
    map_resource: ResMut<GameMapResource>,
    city_system_resource: Res<CitySystemResource>,
    query: Query<(&HexEntity, &MeshMaterial2d<ColorMaterial>)>,
) {
    for _ in reader.read() {
        info!("重置搜索");
        search_resource.auto_search = false;
        if let Some(search) = &mut search_resource.search {
            search.reset();
        }
        ui_state.show_search_result = false;
        ui_state.search_cost = 0;
        ui_state.search_success = false;

        update_map_render(&query, &mut materials, &map_resource.map, &city_system_resource.system);
    }
}

fn mouse_click_to_hex(
    mut writer: MessageWriter<HexClickEvent>,
    input: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    camera: Query<(&Camera, &GlobalTransform)>,
    map_resource: Res<GameMapResource>,
    city_system_resource: Res<CitySystemResource>,
    mut egui_contexts: bevy_egui::EguiContexts,
    app_state: Res<AppState>,
    mut ui_state: ResMut<UiState>,
) {
    if !input.just_pressed(MouseButton::Left) {
        return;
    }

    if let Ok(ctx) = egui_contexts.ctx_mut() {
        if ctx.is_pointer_over_egui() {
            return;
        }
    }

    let window = match windows.single() {
        Ok(w) => w,
        Err(_) => return,
    };
    let (camera, camera_transform) = match camera.single() {
        Ok(c) => c,
        Err(_) => return,
    };

    if let Some(cursor_position) = window.cursor_position() {
        if let Ok(ray) = camera.viewport_to_world(camera_transform, cursor_position) {
            let world_position = ray.origin.truncate();
            let coord = map_resource.grid.from_pixel(world_position.x, world_position.y);
            if let Some(coord) = coord {
                let is_city = city_system_resource.system.get_city_at(&coord).is_some() 
                    || city_system_resource.system.get_city_at_area(&coord).is_some();
                writer.write(HexClickEvent { coord, is_city });
                
                // 搜索模式下：点击城池中心选择起点或终点
                if app_state.is_search_mode() {
                    if let Some(city) = city_system_resource.system.get_city_at(&coord) {
                        if city.owner == CityOwner::Player {
                            ui_state.search_start_city_id = Some(city.id);
                            info!("搜索模式：选择起始城池 ID={}", city.id);
                        } else {
                            ui_state.search_target_city_id = Some(city.id);
                            info!("搜索模式：选择目标城池 ID={}", city.id);
                        }
                    }
                }
            }
        }
    }
}

fn camera_control(
    mut query: Query<&mut Transform, With<Camera>>,
    input: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    mut last_mouse_pos: Local<Option<Vec2>>,
    mut scroll_events: MessageReader<MouseWheel>,
    mut egui_contexts: bevy_egui::EguiContexts,
) {
    let mut transform = match query.single_mut() {
        Ok(t) => t,
        Err(_) => return,
    };
    let window = match windows.single() {
        Ok(w) => w,
        Err(_) => return,
    };

    if let Ok(ctx) = egui_contexts.ctx_mut() {
        if ctx.is_pointer_over_egui() {
            return;
        }
    }

    if input.pressed(MouseButton::Right) {
        if let Some(cursor_pos) = window.cursor_position() {
            if let Some(last_pos) = last_mouse_pos.as_ref() {
                let delta = cursor_pos - *last_pos;
                transform.translation.x -= delta.x * transform.scale.x;
                transform.translation.y += delta.y * transform.scale.y;
            }
            *last_mouse_pos = Some(cursor_pos);
        }
    } else {
        *last_mouse_pos = None;
    }

    for scroll_event in scroll_events.read() {
        let zoom = 1.0 + scroll_event.y * 0.1;
        let current_scale = transform.scale.x;
        let new_scale = (current_scale * zoom).clamp(0.1, 5.0);
        info!("缩放: {} -> {}", current_scale, new_scale);
        transform.scale = Vec3::splat(new_scale);
    }
}

fn draw_ui(
    mut egui_contexts: EguiContexts,
    mut ui_state: ResMut<UiState>,
    app_state: Res<AppState>,
    city_system_resource: Res<CitySystemResource>,
    mut search_resource: ResMut<SearchResource>,
    mut delete_writer: MessageWriter<DeleteCityEvent>,
    mut switch_writer: MessageWriter<SwitchModeEvent>,
    mut save_writer: MessageWriter<SaveMapEvent>,
    mut load_writer: MessageWriter<LoadMapEvent>,
    mut step_writer: MessageWriter<SearchStepEvent>,
    mut reset_writer: MessageWriter<SearchResetEvent>,
    mut fonts_initialized: Local<bool>,
) {
    let ctx = match egui_contexts.ctx_mut() {
        Ok(ctx) => ctx,
        Err(_) => return,
    };
    
    // 加载 CJK 字体（Microsoft YaHei）
    if !*fonts_initialized {
        let mut fonts = egui::FontDefinitions::default();
        
        // 尝试加载 Windows 系统中的 Microsoft YaHei 字体
        if let Ok(font_bytes) = std::fs::read("C:\\Windows\\Fonts\\msyh.ttc") {
            fonts.font_data.insert(
                "msyh".to_string(),
                egui::FontData::from_owned(font_bytes).into(),
            );
            fonts.families.get_mut(&egui::FontFamily::Proportional)
                .unwrap()
                .insert(0, "msyh".to_string());
            fonts.families.get_mut(&egui::FontFamily::Monospace)
                .unwrap()
                .insert(0, "msyh".to_string());
            
            ctx.set_fonts(fonts);
            info!("CJK font loaded successfully");
        } else {
            warn!("Failed to load CJK font, falling back to default");
        }
        
        *fonts_initialized = true;
    }
    
    egui::Window::new("Control Panel")
        .fixed_pos(egui::pos2(10.0, 10.0))
        .fixed_size(egui::vec2(250.0, 450.0))
        .show(ctx, |ui| {
            ui.label("=== Mode ===");
            
            if app_state.is_drawing_mode() {
                ui.radio_value(&mut ui_state.draw_mode, DrawMode::AddPlayerCity, "Add Player City");
                ui.radio_value(&mut ui_state.draw_mode, DrawMode::AddEnemyCity, "Add Enemy City");
                ui.radio_value(&mut ui_state.draw_mode, DrawMode::AddMountain, "Add Mountain");
                ui.radio_value(&mut ui_state.draw_mode, DrawMode::ExpandCityArea, "Expand City Area");
                ui.radio_value(&mut ui_state.draw_mode, DrawMode::ResetCell, "Reset Cell");
                
                ui.separator();
                
                ui.label("=== City Info ===");
                if let Some(id) = ui_state.selected_city_id {
                    if let Some(city) = city_system_resource.system.get_city(id) {
                        ui.label(format!("City ID: {}", city.id));
                        ui.label(format!("Owner: {}", if city.owner == CityOwner::Player { "Player" } else { "Enemy" }));
                        ui.label(format!("Size: {}", city.size()));
                        ui.label(format!("Expansion Cost: {}", city.expansion_cost()));
                        
                        if ui.button("Delete City").clicked() {
                            delete_writer.write(DeleteCityEvent { city_id: id });
                            ui_state.selected_city_id = None;
                        }
                    }
                }
                
                ui.separator();
                
                if ui.button("Switch to Search Mode").clicked() {
                    switch_writer.write(SwitchModeEvent { to_search: true });
                }
                
                if ui.button("Save Map").clicked() {
                    save_writer.write(SaveMapEvent);
                }
                
                if ui.button("Load Map").clicked() {
                    load_writer.write(LoadMapEvent);
                }
            } else {
                ui.label("=== Search Mode ===");
                
                // 起始城池（点击地图上的玩家城池中心选择）
                ui.label("Start City (Click Player City):");
                if let Some(id) = ui_state.search_start_city_id {
                    ui.label(format!("Selected: City {}", id));
                } else {
                    ui.label("Not selected");
                }
                
                // 目标城池（点击地图上的敌方城池中心选择）
                ui.label("Target City (Click Enemy City):");
                if let Some(id) = ui_state.search_target_city_id {
                    ui.label(format!("Selected: City {}", id));
                } else {
                    ui.label("Not selected");
                }
                
                ui.separator();
                
                // 算法选择下拉框
                ui.label("Algorithm:");
                egui::ComboBox::from_id_salt("algorithm_selector")
                    .selected_text(search::interface::get_algorithm_name(ui_state.selected_algorithm))
                    .show_ui(ui, |ui| {
                        for algo_type in search::interface::get_all_algorithm_types() {
                            ui.selectable_value(
                                &mut ui_state.selected_algorithm,
                                algo_type,
                                search::interface::get_algorithm_name(algo_type),
                            );
                        }
                    });
                
                // 算法描述
                ui.label(format!("Description: {}", search::interface::get_algorithm_description(ui_state.selected_algorithm)));
                
                ui.separator();
                
                ui.label(format!("Search Speed: {:.1}x", ui_state.search_speed));
                ui.add(egui::Slider::new(&mut ui_state.search_speed, 0.1..=2.0));
                
                if ui.button("Step Search").clicked() {
                    step_writer.write(SearchStepEvent);
                }
                
                if ui.button("Auto Search").clicked() {
                    search_resource.auto_search = true;
                }
                
                if ui.button("Reset Search").clicked() {
                    reset_writer.write(SearchResetEvent);
                }
                
                if ui.button("Switch to Draw Mode").clicked() {
                    switch_writer.write(SwitchModeEvent { to_search: false });
                }
                
                ui.separator();
                
                if ui_state.show_search_result {
                    ui.label(format!("Search Result: {}", if ui_state.search_success { "Success" } else { "Failed" }));
                    ui.label(format!("Total Cost: {}", ui_state.search_cost));
                }
            }
        });
}