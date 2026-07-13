//! # 游戏模块
//!
//! 定义游戏的全局状态、模式管理和事件系统。
//!
//! ## 子模块
//! - `state`: 应用状态和游戏模式定义
//! - `events`: 游戏事件类型定义（Bevy 0.19 消息系统）
//! - `systems`: 游戏系统函数

pub mod events;
pub mod state;
pub mod systems;

