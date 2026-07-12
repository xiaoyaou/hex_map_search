//! # 渲染颜色模块
//!
//! 定义地图渲染使用的所有颜色常量，使用 Bevy 0.19 的 sRGB 颜色 API。
//!
//! ## 颜色分类
//! - 地块基础颜色（空白、山脉）
//! - 城池颜色（玩家城池中心/区域、敌方城池中心/区域）
//! - 搜索可视化颜色（已访问、前沿、已扩展）
//! - UI 辅助颜色（轮廓、边界）

use bevy::prelude::Color;

/// 空白地块颜色（灰白色）
pub const COLOR_EMPTY: Color = Color::srgb(0.85, 0.85, 0.85);

/// 山脉地块颜色（棕色）
pub const COLOR_MOUNTAIN: Color = Color::srgb(0.6, 0.5, 0.4);

/// 玩家城池中心颜色（深蓝色）
pub const COLOR_PLAYER_CITY_CENTER: Color = Color::srgb(0.2, 0.4, 0.8);

/// 玩家城池区域颜色（浅蓝色）
pub const COLOR_PLAYER_CITY_AREA: Color = Color::srgb(0.3, 0.5, 0.9);

/// 敌方城池中心颜色（深红色）
pub const COLOR_ENEMY_CITY_CENTER: Color = Color::srgb(0.8, 0.2, 0.2);

/// 敌方城池区域颜色（浅红色）
pub const COLOR_ENEMY_CITY_AREA: Color = Color::srgb(0.9, 0.3, 0.3);

/// 搜索已访问颜色（浅绿）
pub const COLOR_VISITED: Color = Color::srgb(0.6, 0.8, 0.6);

/// 搜索前沿颜色（黄色）
pub const COLOR_FRONTIER: Color = Color::srgb(0.8, 0.8, 0.6);

/// 搜索已扩展颜色（绿色）
pub const COLOR_EXPANDED: Color = Color::srgb(0.2, 0.8, 0.2);

/// 搜索连通路径颜色（亮黄色，用于标记最终路径）
pub const COLOR_PATH: Color = Color::srgb(1.0, 1.0, 0.0);

/// 搜索起始城池高亮颜色（亮青色）
pub const COLOR_START_CITY: Color = Color::srgb(0.0, 1.0, 1.0);

/// 搜索目标城池高亮颜色（亮橙色，与红色城池中心形成高对比度）
pub const COLOR_TARGET_CITY: Color = Color::srgb(1.0, 0.5, 0.0);

/// 边界线颜色（黑色）
pub const COLOR_BOUNDARY: Color = Color::srgb(0.0, 0.0, 0.0);

/// 六边形轮廓颜色（深灰色）
pub const COLOR_OUTLINE: Color = Color::srgb(0.2, 0.2, 0.2);
