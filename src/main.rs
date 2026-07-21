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
//! - `ui/` - 用户界面系统
//! - `input/` - 输入处理系统

use bevy::prelude::*;
use bevy::window::WindowResolution;
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};

mod city;
mod game;
mod hex;
mod input;
mod map;
mod render;
mod search;
mod ui;

use city::systems::{handle_delete_city, handle_hex_click};
use game::events::{DeleteCityEvent, HexClickEvent, LoadMapEvent, SaveMapEvent, SearchResetEvent, SearchStepEvent, SwitchModeEvent};
use game::state::AppState;
use game::systems::{handle_load_map, handle_save_map, handle_switch_mode, setup};
use input::systems::{camera_control, mouse_click_to_hex};
use render::systems::update_city_highlights;
use search::interface::SearchResource;
use search::systems::{handle_search_auto, handle_search_init, handle_search_reset, handle_search_step};
use ui::systems::{UiState, draw_ui};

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
                handle_hex_click,       // 处理六边形点击事件（绘制/搜索模式）
                handle_switch_mode,     // 处理模式切换
                handle_delete_city,     // 处理城池删除
                handle_save_map,        // 处理地图保存
                handle_load_map,        // 处理地图加载
                handle_search_init,     // 搜索算法初始化（检测城池选择和算法变更）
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