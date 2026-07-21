//! # 搜索算法接口模块
//!
//! 定义可插拔的搜索算法接口和可视化状态结构。
//!
//! ## 设计理念
//! 采用策略模式（Strategy Pattern），将搜索算法设计为可插拔模块，
//! 允许在不修改主程序的情况下替换不同的搜索实现。
//!
//! ## 核心组件
//! - `SearchAlgorithm`: 搜索算法 trait，定义统一接口
//! - `SearchVisualizationState`: 搜索可视化状态，用于渲染搜索过程
//! - `ExpansionStep`: 单次扩展步骤的数据结构

use bevy::prelude::*;
use std::collections::HashSet;

use crate::city::manager::{City, CityOwner};
use crate::hex::coordinates::HexCoord;
use crate::map::data::GameMap;

/// 搜索扩展步骤
///
/// 记录搜索算法中每次扩展操作的详细信息，用于可视化和结果分析。
#[derive(Clone, Debug)]
pub struct ExpansionStep {
    /// 被扩展的六边形坐标
    pub coord: HexCoord,
    /// 执行扩展的城池 ID
    pub city_id: u32,
    /// 本次扩展的成本
    pub cost: u32,
    /// 累计总成本
    pub total_cost: u32,
}

/// 搜索可视化状态
///
/// 存储搜索算法的当前状态，用于实时渲染搜索过程。
#[derive(Clone, Debug)]
pub struct SearchVisualizationState {
    /// 已访问的坐标集合（已处理过的地块）
    pub visited: HashSet<HexCoord>,
    /// 前沿坐标集合（待处理的候选地块）
    pub frontier: HashSet<HexCoord>,
    /// 初始城池坐标集合（搜索开始时玩家城池的区域，用于保留原始颜色）
    pub initial_city_coords: HashSet<HexCoord>,
    /// 所有扩展步骤的记录
    pub expansions: Vec<ExpansionStep>,
    /// 累计总成本
    pub total_cost: u32,
    /// 当前正在扩展的城池 ID
    pub current_city: u32,
    /// 搜索是否已完成（用于显示最终路径颜色）
    pub is_complete: bool,
}

/// 搜索算法接口（可插拔设计）
///
/// 定义搜索算法的统一接口，所有搜索实现都必须实现此 trait。
///
/// 设计要求：
/// - 实现 `Send + Sync` 以便在多线程环境中使用
/// - 支持单步执行和自动执行
/// - 提供可视化状态用于渲染
/// - 提供算法元数据用于 UI 显示和选择
pub trait SearchAlgorithm: Send + Sync {
    /// 获取算法名称（用于 UI 显示）
    fn name(&self) -> &str;

    /// 获取算法描述（用于 UI 显示）
    fn description(&self) -> &str;

    /// 执行一次搜索步骤
    ///
    /// 返回值：Some(ExpansionStep) 表示成功执行一步，None 表示搜索已完成或失败。
    fn step(&mut self) -> Option<ExpansionStep>;

    /// 检查搜索是否已完成（成功或失败）
    fn is_complete(&self) -> bool;

    /// 检查搜索是否成功（玩家城池与敌方城池连通）
    fn is_success(&self) -> bool;

    /// 获取当前的可视化状态
    fn visualization_state(&self) -> SearchVisualizationState;

    /// 获取搜索结果（如果成功）
    ///
    /// 返回值：Some((扩展步骤列表, 总成本)) 表示成功，None 表示失败。
    fn get_result(&self) -> Option<(Vec<ExpansionStep>, u32)>;

    /// 获取所有城池数据的引用
    fn get_cities(&self) -> &[City];

    /// 重置搜索状态（从头开始）
    fn reset(&mut self);
}

/// 搜索算法配置
///
/// 存储初始化搜索算法所需的所有参数。
/// 所有搜索算法都使用统一的配置接口，便于工厂函数创建。
pub struct SearchAlgorithmConfig {
    /// 游戏地图
    pub map: GameMap,
    /// 所有城池数据
    pub cities: Vec<City>,
    /// 起始城池 ID（玩家城池）
    pub start_city_id: u32,
    /// 目标城池 ID（敌方城池）
    pub target_city_id: u32,
}

/// 算法类型枚举（用于 UI 选择和工厂函数匹配）
///
/// 新增算法时，只需在此枚举中添加新成员，并在工厂函数中实现对应的创建逻辑。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum AlgorithmType {
    /// 多源贪心搜索算法（默认算法）
    #[default]
    MultiSourceGreedy,
    /// 精准搜索算法（基于动态规划的最优解搜索）
    PreciseSearch,
}

/// 获取所有可用算法类型列表（用于 UI 下拉框）
pub fn get_all_algorithm_types() -> Vec<AlgorithmType> {
    vec![AlgorithmType::MultiSourceGreedy, AlgorithmType::PreciseSearch]
}

/// 获取算法类型的显示名称（用于 UI 显示）
pub fn get_algorithm_name(algo_type: AlgorithmType) -> &'static str {
    match algo_type {
        AlgorithmType::MultiSourceGreedy => "多源贪心搜索",
        AlgorithmType::PreciseSearch => "精准搜索",
    }
}

/// 获取算法类型的描述（用于 UI 显示）
pub fn get_algorithm_description(algo_type: AlgorithmType) -> &'static str {
    match algo_type {
        AlgorithmType::MultiSourceGreedy => {
            "从玩家城池同时扩展，选择成本最低的方向。贪心策略，速度快但不一定找到最优解。"
        }
        AlgorithmType::PreciseSearch => {
            "基于动态规划的最优解搜索，遍历状态空间找到最低成本方案。保证最优但状态空间较大时性能可能受限。"
        }
    }
}

/// 搜索算法工厂函数
///
/// 根据算法类型创建对应的搜索算法实例，实现算法的可插拔性。
///
/// 参数：
/// - algo_type: 算法类型
/// - config: 搜索算法配置
///
/// 返回值：成功返回 Box<dyn SearchAlgorithm>，失败返回 None。
pub fn create_search_algorithm(
    algo_type: AlgorithmType,
    config: SearchAlgorithmConfig,
) -> Option<Box<dyn SearchAlgorithm>> {
    match algo_type {
        AlgorithmType::MultiSourceGreedy => Some(Box::new(
            crate::search::algorithm::MultiSourceGreedySearch::new(config),
        )),
        AlgorithmType::PreciseSearch => Some(Box::new(
            crate::search::precise_search::PreciseSearch::new(config),
        )),
    }
}

/// 从城池列表中筛选出所有玩家城池的 ID
pub fn find_all_player_cities(cities: &[City]) -> Vec<u32> {
    cities
        .iter()
        .filter(|c| c.owner == CityOwner::Player)
        .map(|c| c.id)
        .collect()
}

/// 从城池列表中筛选出所有敌方城池的 ID
pub fn find_all_enemy_cities(cities: &[City]) -> Vec<u32> {
    cities
        .iter()
        .filter(|c| c.owner == CityOwner::Enemy)
        .map(|c| c.id)
        .collect()
}

/// 搜索资源 - 管理搜索算法状态
#[derive(Resource, Default)]
pub struct SearchResource {
    /// 当前搜索算法实例（可插拔）
    pub search: Option<Box<dyn SearchAlgorithm>>,
    /// 是否启用自动搜索
    pub auto_search: bool,
    /// 上次搜索步骤的时间戳
    pub last_step_time: f32,
}
