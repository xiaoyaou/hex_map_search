//! # 渲染模块
//!
//! 实现六边形网格的渲染功能，包括网格创建、颜色定义和坐标转换。
//!
//! ## 子模块
//! - `colors`: 渲染颜色常量定义
//! - `hex_mesh`: 六边形网格创建和坐标转换

pub mod colors;
pub mod hex_mesh;

pub use colors::*;
pub use hex_mesh::*;
