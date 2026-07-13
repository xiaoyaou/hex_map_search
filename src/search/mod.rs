//! # 搜索模块
//!
//! 提供可插拔的搜索算法接口和实现，支持多源贪心搜索和并查集数据结构。
//!
//! ## 子模块
//! - `interface`: 搜索算法接口定义
//! - `algorithm`: 多源贪心搜索实现
//! - `union_find`: 并查集数据结构
//! - `systems`: 搜索系统函数

pub mod algorithm;
pub mod interface;
pub mod systems;
pub mod union_find;

