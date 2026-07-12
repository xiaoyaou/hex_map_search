//! # 游戏状态模块
//!
//! 定义游戏的全局状态和模式管理，包括应用配置参数和游戏模式切换。
//!
//! ## 核心组件
//! - `GameMode`: 游戏模式枚举（绘制模式/搜索模式）
//! - `AppState`: 应用状态资源，存储全局配置参数

use bevy::prelude::*;

/// 游戏模式枚举
/// 
/// 定义游戏的两种主要模式：
/// - Drawing: 绘制模式，允许玩家编辑地图（添加城池、山脉等）
/// - Search: 搜索模式，执行连通性搜索算法
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GameMode {
    /// 绘制模式（地图编辑）
    Drawing,
    /// 搜索模式（连通性搜索）
    Search,
}

/// 应用状态资源
/// 
/// 存储游戏的全局配置参数和当前模式，作为 Bevy ECS 资源使用。
/// 
/// **默认值**：
/// - map_radius: 30（地图半径）
/// - min_city_distance: 5（城池最小距离）
/// - max_expansion_radius: 5（最大扩展半径）
/// - hex_size: 15.0（六边形大小）
#[derive(Resource)]
pub struct AppState {
    /// 当前游戏模式
    mode: GameMode,
    /// 地图半径（从中心到边缘的最大距离）
    map_radius: i32,
    /// 城池之间的最小距离限制
    min_city_distance: i32,
    /// 城池最大扩展半径
    max_expansion_radius: i32,
    /// 六边形大小（顶点到中心的距离，用于像素坐标转换）
    hex_size: f32,
}

impl Default for AppState {
    /// 创建默认的应用状态
    fn default() -> Self {
        Self {
            mode: GameMode::Drawing,
            map_radius: 30,
            min_city_distance: 5,
            max_expansion_radius: 5,
            hex_size: 15.0,
        }
    }
}

impl AppState {
    /// 检查当前是否为绘制模式
    pub fn is_drawing_mode(&self) -> bool {
        self.mode == GameMode::Drawing
    }

    /// 检查当前是否为搜索模式
    pub fn is_search_mode(&self) -> bool {
        self.mode == GameMode::Search
    }

    /// 设置游戏模式
    pub fn set_mode(&mut self, mode: GameMode) {
        self.mode = mode;
    }

    /// 获取地图半径
    pub fn map_radius(&self) -> i32 {
        self.map_radius
    }

    /// 获取城池最小距离限制
    pub fn min_city_distance(&self) -> i32 {
        self.min_city_distance
    }

    /// 获取城池最大扩展半径
    pub fn max_expansion_radius(&self) -> i32 {
        self.max_expansion_radius
    }

    /// 获取六边形大小
    pub fn hex_size(&self) -> f32 {
        self.hex_size
    }

    /// 设置地图半径
    /// 
    /// **注意**：根据项目规则，禁止擅自修改地图半径。
    /// 如果需要修改地图半径，应该从其他方面考虑解决方案。
    pub fn set_map_radius(&mut self, radius: i32) {
        self.map_radius = radius;
    }

    /// 设置城池最小距离限制
    pub fn set_min_city_distance(&mut self, distance: i32) {
        self.min_city_distance = distance;
    }

    /// 设置城池最大扩展半径
    pub fn set_max_expansion_radius(&mut self, radius: i32) {
        self.max_expansion_radius = radius;
    }
}
