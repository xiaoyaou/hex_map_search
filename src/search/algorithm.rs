//! # 搜索算法实现模块
//!
//! 实现多源贪心搜索算法（Multi-Source Greedy Search），用于寻找从玩家城池扩展到敌方城池的最优路径。
//!
//! ## 算法原理
//! 使用贪心策略，每次选择成本最低的扩展方向，逐步扩展玩家城池区域，
//! 直到与敌方城池相邻（连通）或无法继续扩展为止。
//!
//! ## 数据结构
//! - `BinaryHeap`: 优先队列，用于选择最低成本的扩展
//! - `HashSet`: 用于快速判断坐标是否在已访问或前沿集合中

use std::collections::{BinaryHeap, HashMap, HashSet};

use crate::city::system::{City, CityOwner};
use crate::hex::coordinates::HexCoord;
use crate::map::data::GameMap;
use super::interface::{ExpansionStep, SearchAlgorithm, SearchAlgorithmConfig, SearchVisualizationState};

/// 扩展成本结构体（用于优先队列）
/// 
/// 存储单次扩展的成本信息，实现 Ord trait 以支持在 BinaryHeap 中排序。
/// 
/// **排序规则**：按 cost 升序排列（cost 越低优先级越高），实现最小堆行为。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ExpansionCost {
    /// 本次扩展的成本
    cost: u32,
    /// 目标坐标
    coord: HexCoord,
    /// 执行扩展的城池 ID
    city_id: u32,
    /// 累计总成本
    total_cost: u32,
}

impl Ord for ExpansionCost {
    /// 比较函数：实现最小堆（反转比较顺序）
    /// 
    /// BinaryHeap 默认是最大堆，通过反转比较顺序实现最小堆行为，
    /// 确保成本最低的扩展步骤优先被处理。
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.cost.cmp(&self.cost)
    }
}

impl PartialOrd for ExpansionCost {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// 搜索状态（内部使用）
/// 
/// 存储搜索过程中的所有中间状态，包括已访问坐标、前沿队列、扩展记录和路径追踪。
struct SearchState {
    /// 已访问的坐标集合（已处理过的地块）
    visited: HashSet<HexCoord>,
    /// 前沿优先队列（待处理的候选扩展，按成本排序）
    frontier: BinaryHeap<ExpansionCost>,
    /// 前沿坐标集合（用于快速判断坐标是否在前沿中，O(1) 时间复杂度）
    frontier_set: HashSet<HexCoord>,
    /// 路径追踪：记录每个扩展坐标的父节点和对应的城池 ID
    /// (子坐标 -> (父坐标, 城池ID))，用于回溯连通路径
    parent_map: HashMap<HexCoord, (HexCoord, u32)>,
    /// 初始城池坐标集合（搜索开始时玩家城池的区域，用于保留原始颜色）
    initial_city_coords: HashSet<HexCoord>,
    /// 所有扩展步骤的记录（搜索过程中记录所有步骤，完成后裁剪为路径）
    expansions: Vec<ExpansionStep>,
    /// 累计总成本
    total_cost: u32,
    /// 当前正在扩展的城池 ID
    current_city: u32,
}

/// 多源贪心搜索算法实现
/// 
/// 从多个玩家城池同时开始扩展，每次选择成本最低的扩展方向，
/// 直到与目标敌方城池连通或无法继续扩展。
/// 
/// **算法特点**：
/// - 贪心策略：每次选择成本最低的扩展
/// - 多源并发：多个玩家城池同时扩展
/// - 实时可视化：支持单步执行和自动执行
pub struct MultiSourceGreedySearch {
    /// 游戏地图（用于地形检查）
    map: GameMap,
    /// 所有城池数据（包含玩家城池和敌方城池）
    cities: Vec<City>,
    /// 起始城池 ID 列表（玩家城池）
    start_city_ids: Vec<u32>,
    /// 目标城池 ID（敌方城池）
    target_city_id: u32,
    /// 搜索状态（内部状态）
    state: SearchState,
    /// 搜索是否已完成（成功或失败）
    is_complete: bool,
    /// 搜索是否成功
    is_success: bool,
}

impl MultiSourceGreedySearch {
    /// 创建新的多源贪心搜索实例（使用配置结构体）
    /// 
    /// 参数：
    /// - config: 搜索算法配置（包含地图、城池、起始城池、目标城池）
    /// 
    /// **初始化流程**：
    /// 1. 将所有玩家城池的初始区域标记为已访问
    /// 2. 将玩家城池周围可扩展的邻居加入前沿队列
    /// 3. 计算每个前沿位置的扩展成本
    pub fn new(config: SearchAlgorithmConfig) -> Self {
        let map = config.map;
        let cities = config.cities;
        let start_city_ids = config.start_city_ids;
        let target_city_id = config.target_city_id;
        let mut visited = HashSet::new();
        let mut frontier = BinaryHeap::new();
        let mut frontier_set = HashSet::new();
        let mut initial_city_coords = HashSet::new();

        for city_id in &start_city_ids {
            if let Some(city) = cities.iter().find(|c| c.id == *city_id) {
                for coord in &city.area {
                    visited.insert(*coord);
                    for neighbor in coord.neighbors() {
                        if !visited.contains(&neighbor) && city.can_expand_to(&neighbor, &map) {
                            let cost = city.expansion_cost();
                            frontier.push(ExpansionCost {
                                cost,
                                coord: neighbor,
                                city_id: *city_id,
                                total_cost: cost,
                            });
                            frontier_set.insert(neighbor);
                        }
                    }
                }
            }
        }

        // 将所有城池的区域坐标添加到 initial_city_coords 和 visited（包括玩家和敌方城池）
        // 这确保：
        // 1. 搜索过程中和搜索结束后，城池区域始终保持原始颜色不变（initial_city_coords）
        // 2. 搜索不会穿过其他城池的区域，只能扩展到真正空白的单元格（visited）
        for city in &cities {
            for coord in &city.area {
                initial_city_coords.insert(*coord);
                visited.insert(*coord);
            }
        }

        Self {
            map,
            cities,
            start_city_ids,
            target_city_id,
            state: SearchState {
                visited,
                frontier,
                frontier_set,
                parent_map: HashMap::new(),
                initial_city_coords,
                expansions: Vec::new(),
                total_cost: 0,
                current_city: 0,
            },
            is_complete: false,
            is_success: false,
        }
    }

    /// 执行一次搜索步骤（内部方法）
    /// 
    /// **步骤流程**：
    /// 1. 从前沿队列中取出成本最低的扩展
    /// 2. 跳过已访问的坐标（避免重复处理）
    /// 3. 将坐标标记为已访问，并记录父节点关系（用于路径回溯）
    /// 4. 扩展城池区域到目标坐标
    /// 5. 检查是否与敌方城池连通
    /// 6. 如果连通，执行路径回溯和裁剪，标记搜索成功并返回
    /// 7. 否则，将新坐标的邻居加入前沿队列
    /// 
    /// 返回值：Some(ExpansionStep) 表示成功执行一步，None 表示搜索已完成或失败。
    fn do_step(&mut self) -> Option<ExpansionStep> {
        if self.is_complete {
            return None;
        }

        while let Some(expansion) = self.state.frontier.pop() {
            self.state.frontier_set.remove(&expansion.coord);
            
            // 跳过已访问的坐标（可能已被其他城池扩展）
            if self.state.visited.contains(&expansion.coord) {
                continue;
            }

            // 标记为已访问
            self.state.visited.insert(expansion.coord);

            // 记录父节点关系（用于路径回溯）
            // 找到该扩展的来源坐标（父节点）
            if let Some(city) = self.cities.iter().find(|c| c.id == expansion.city_id) {
                // 找到与当前坐标相邻的城池区域坐标作为父节点
                for area_coord in &city.area {
                    if area_coord.distance(&expansion.coord) == 1 {
                        self.state.parent_map.insert(expansion.coord, (*area_coord, expansion.city_id));
                        break;
                    }
                }
            }

            // 扩展城池区域到目标坐标
            {
                let current_city = self.cities.iter_mut().find(|c| c.id == expansion.city_id).unwrap();
                current_city.expand_to(&expansion.coord);
            }

            // 创建扩展步骤记录
            let step = ExpansionStep {
                coord: expansion.coord,
                city_id: expansion.city_id,
                cost: expansion.cost,
                total_cost: expansion.total_cost,
            };

            // 更新搜索状态
            self.state.expansions.push(step.clone());
            self.state.total_cost += expansion.cost;
            self.state.current_city = expansion.city_id;

            // 检查连通性（玩家城池是否与敌方城池相邻）
            if self.check_connectivity() {
                self.is_complete = true;
                self.is_success = true;
                // 执行路径回溯和裁剪，只保留与连通相关的路径
                self.prune_to_path(expansion.coord);
                return Some(step);
            }

            // 将新坐标的邻居加入前沿队列（如果可扩展）
            {
                let current_city = self.cities.iter().find(|c| c.id == expansion.city_id).unwrap();
                for neighbor in expansion.coord.neighbors() {
                    if !self.state.visited.contains(&neighbor) 
                        && !self.state.frontier_set.contains(&neighbor)
                        && current_city.can_expand_to(&neighbor, &self.map) {
                        let cost = current_city.expansion_cost();
                        self.state.frontier.push(ExpansionCost {
                            cost,
                            coord: neighbor,
                            city_id: expansion.city_id,
                            total_cost: self.state.total_cost + cost,
                        });
                        self.state.frontier_set.insert(neighbor);
                    }
                }
            }

            return Some(step);
        }

        // 前沿队列为空，搜索失败
        self.is_complete = true;
        self.is_success = false;
        None
    }

    /// 路径回溯与裁剪（内部方法）
    /// 
    /// 当搜索成功时，通过 parent_map 回溯从连通点到起始城池的完整路径，
    /// 然后重新计算路径上每个扩展步骤的正确成本（因为搜索过程中城池规模被非路径扩展影响），
    /// 最后裁剪掉所有与连通路径无关的扩展步骤。
    /// 
    /// 参数：connecting_coord - 与敌方城池相邻的扩展坐标
    fn prune_to_path(&mut self, connecting_coord: HexCoord) {
        // 回溯路径：从连通点到起始城池
        let mut path_coords = Vec::new();
        let mut current_coord = connecting_coord;
        
        // 回溯直到到达起始城池（原始城池单元格没有父节点条目）
        loop {
            path_coords.push(current_coord);
            
            // 获取父节点，原始城池单元格没有父节点条目
            match self.state.parent_map.get(&current_coord) {
                Some(&(parent_coord, _)) => {
                    current_coord = parent_coord;
                }
                None => {
                    break;
                }
            }
        }
        
        // 反转路径（从起始到连通点）
        path_coords.reverse();
        
        // 重新初始化城池状态（只保留中心点）
        for city in &mut self.cities {
            let mut area = HashSet::new();
            area.insert(city.center);
            city.area = area;
        }
        
        // 重新计算路径上每个步骤的成本
        let mut pruned_expansions = Vec::new();
        let mut pruned_total_cost = 0;
        
        for &coord in &path_coords {
            // 获取该坐标所属的城池 ID
            let city_id = if let Some(&(_, cid)) = self.state.parent_map.get(&coord) {
                cid
            } else {
                continue;
            };
            
            // 获取当前城池并计算扩展成本
            if let Some(city) = self.cities.iter_mut().find(|c| c.id == city_id) {
                let cost = city.expansion_cost();
                pruned_total_cost += cost;
                
                // 执行扩展
                city.expand_to(&coord);
                
                // 创建路径步骤记录
                pruned_expansions.push(ExpansionStep {
                    coord,
                    city_id,
                    cost,
                    total_cost: pruned_total_cost,
                });
            }
        }
        
        // 更新搜索状态为裁剪后的路径
        self.state.expansions = pruned_expansions;
        self.state.total_cost = pruned_total_cost;
        
        // 更新 visited 为路径上的坐标（用于可视化）
        let mut path_visited = HashSet::new();
        for city in &self.cities {
            for coord in &city.area {
                path_visited.insert(*coord);
            }
        }
        self.state.visited = path_visited;
        self.state.frontier_set.clear();
        self.state.frontier.clear();
    }

    /// 检查玩家城池是否与目标敌方城池连通
    /// 
    /// 遍历所有玩家城池，检查是否有任何一个与目标敌方城池相邻。
    /// 如果相邻，则认为连通成功。
    fn check_connectivity(&self) -> bool {
        let target_city = self.cities.iter().find(|c| c.id == self.target_city_id).unwrap();

        for start_id in &self.start_city_ids {
            if let Some(start_city) = self.cities.iter().find(|c| c.id == *start_id) {
                if start_city.is_adjacent(target_city) {
                    return true;
                }
            }
        }

        false
    }

    /// 获取当前搜索状态（只读）
    pub fn state(&self) -> &SearchState {
        &self.state
    }
}

impl SearchAlgorithm for MultiSourceGreedySearch {
    /// 获取算法名称
    fn name(&self) -> &str {
        "多源贪心搜索"
    }

    /// 获取算法描述
    fn description(&self) -> &str {
        "从多个玩家城池同时扩展，每次选择成本最低的方向，直到与敌方城池连通。贪心策略，不一定找到最优解，但执行速度快。"
    }

    /// 执行一次搜索步骤
    fn step(&mut self) -> Option<ExpansionStep> {
        self.do_step()
    }

    /// 检查搜索是否已完成
    fn is_complete(&self) -> bool {
        self.is_complete
    }

    /// 检查搜索是否成功
    fn is_success(&self) -> bool {
        self.is_success
    }

    /// 获取当前的可视化状态
    /// 
    /// 克隆当前搜索状态，用于渲染搜索过程。
    fn visualization_state(&self) -> SearchVisualizationState {
        SearchVisualizationState {
            visited: self.state.visited.clone(),
            frontier: self.state.frontier_set.clone(),
            initial_city_coords: self.state.initial_city_coords.clone(),
            expansions: self.state.expansions.clone(),
            total_cost: self.state.total_cost,
            current_city: self.state.current_city,
            is_complete: self.is_complete,
        }
    }

    /// 获取搜索结果（如果成功）
    /// 
    /// 返回值：Some((扩展步骤列表, 总成本)) 表示成功，None 表示失败。
    fn get_result(&self) -> Option<(Vec<ExpansionStep>, u32)> {
        if self.is_success {
            Some((self.state.expansions.clone(), self.state.total_cost))
        } else {
            None
        }
    }

    /// 获取所有城池数据的引用
    fn get_cities(&self) -> &[City] {
        &self.cities
    }

    /// 重置搜索状态（从头开始）
    /// 
    /// **重置流程**：
    /// 1. 恢复地图和城池的原始状态（城池区域回到只有中心点）
    /// 2. 重新初始化已访问集合和前沿队列
    /// 3. 重置完成标志和成功标志
    fn reset(&mut self) {
        let original_map = self.map.clone();
        let mut original_cities = self.cities.clone();

        // 将所有城池区域恢复为只有中心点
        for city in &mut original_cities {
            let mut area = HashSet::new();
            area.insert(city.center);
            city.area = area;
        }

        // 重新初始化搜索状态
        let mut visited = HashSet::new();
        let mut frontier = BinaryHeap::new();
        let mut frontier_set = HashSet::new();
        let mut initial_city_coords = HashSet::new();

        for city_id in &self.start_city_ids {
            if let Some(city) = original_cities.iter().find(|c| c.id == *city_id) {
                for coord in &city.area {
                    visited.insert(*coord);
                    for neighbor in coord.neighbors() {
                        if !visited.contains(&neighbor) && city.can_expand_to(&neighbor, &original_map) {
                            let cost = city.expansion_cost();
                            frontier.push(ExpansionCost {
                                cost,
                                coord: neighbor,
                                city_id: *city_id,
                                total_cost: cost,
                            });
                            frontier_set.insert(neighbor);
                        }
                    }
                }
            }
        }

        // 将所有城池的区域坐标添加到 initial_city_coords 和 visited（包括玩家和敌方城池）
        for city in &original_cities {
            for coord in &city.area {
                initial_city_coords.insert(*coord);
                visited.insert(*coord);
            }
        }

        // 更新状态
        self.state = SearchState {
            visited,
            frontier,
            frontier_set,
            parent_map: HashMap::new(),
            initial_city_coords,
            expansions: Vec::new(),
            total_cost: 0,
            current_city: 0,
        };
        self.is_complete = false;
        self.is_success = false;
        self.map = original_map;
        self.cities = original_cities;
    }
}
