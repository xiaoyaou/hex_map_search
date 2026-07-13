//! # 游戏事件模块
//!
//! 定义游戏中使用的所有自定义事件类型（Bevy 0.19 消息系统）。
//!
//! ## 事件列表
//! - `SwitchModeEvent`: 模式切换事件
//! - `DeleteCityEvent`: 删除城池事件
//! - `SaveMapEvent`: 保存地图事件
//! - `LoadMapEvent`: 加载地图事件
//! - `SearchStepEvent`: 单步搜索事件
//! - `SearchAutoEvent`: 自动搜索事件
//! - `SearchResetEvent`: 搜索重置事件
//! - `HexClickEvent`: 六边形点击事件

use bevy::prelude::*;

/// 模式切换事件
/// 
/// 在绘制模式和搜索模式之间切换。
#[derive(Message)]
pub struct SwitchModeEvent {
    /// true: 切换到搜索模式, false: 切换到绘制模式
    pub to_search: bool,
}

/// 删除城池事件
/// 
/// 删除指定 ID 的城池及其所有区域。
#[derive(Message)]
pub struct DeleteCityEvent {
    /// 要删除的城池 ID
    pub city_id: u32,
}

/// 保存地图事件
/// 
/// 将当前地图状态保存到文件（map_save.json）。
#[derive(Message)]
pub struct SaveMapEvent;

/// 加载地图事件
/// 
/// 从文件（map_save.json）加载地图状态。
#[derive(Message)]
pub struct LoadMapEvent;

/// 单步搜索事件
/// 
/// 执行一次搜索步骤（用于手动控制搜索过程）。
#[derive(Message)]
pub struct SearchStepEvent;

/// 自动搜索事件
/// 
/// 启动自动搜索（按时间间隔自动执行搜索步骤）。
#[derive(Message)]
pub struct SearchAutoEvent;

/// 搜索重置事件
/// 
/// 重置搜索状态，停止所有搜索活动。
#[derive(Message)]
pub struct SearchResetEvent;

/// 六边形点击事件
/// 
/// 当用户点击地图上的六边形地块时触发。
#[derive(Message)]
pub struct HexClickEvent {
    /// 被点击的六边形坐标
    pub coord: crate::hex::HexCoord,
    /// 该坐标是否属于城池（中心或区域）
    pub is_city: bool,
}
