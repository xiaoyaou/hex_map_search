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
//! - `UnionFind`: 追踪己方城池之间的连通性

use std::collections::{BinaryHeap, HashMap, HashSet};

use crate::city::manager::{City, CityOwner};
use crate::hex::coordinates::HexCoord;
use crate::map::data::GameMap;
use super::interface::{ExpansionStep, SearchAlgorithm, SearchAlgorithmConfig, SearchVisualizationState};
use super::union_find::UnionFind;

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
    /// 跨城池桥接：当两个城池因扩张而连通时，记录对方城池的原始地块到扩张地块的桥接
    /// (对方城池原始地块 -> (扩张地块, 扩张方城池ID))
    /// 用于 prune_to_path 回溯时跨城池追踪完整路径
    bridge_map: HashMap<HexCoord, (HexCoord, u32)>,
    /// 初始城池坐标集合（搜索开始时所有城池的区域，用于保留原始颜色）
    initial_city_coords: HashSet<HexCoord>,
    /// 所有扩展步骤的记录（搜索过程中记录所有步骤，完成后裁剪为路径）
    expansions: Vec<ExpansionStep>,
    /// 累计总成本
    total_cost: u32,
    /// 当前正在扩展的城池 ID
    current_city: u32,
    /// 己方城池连通性（并查集，追踪哪些己方城池已连通）
    city_union_find: UnionFind<u32>,
}

/// 多源贪心搜索算法实现
/// 
/// 从所有己方城池同时开始扩展，每次选择成本最低的扩展方向，
/// 直到与目标敌方城池连通或无法继续扩展。
/// 
/// **算法特点**：
/// - 贪心策略：每次选择成本最低的扩展
/// - 多源并发：所有己方城池均可扩展
/// - 并查集追踪：实时追踪己方城池之间的连通性
/// - 实时可视化：支持单步执行和自动执行
pub struct MultiSourceGreedySearch {
    /// 游戏地图（用于地形检查）
    map: GameMap,
    /// 原始城池数据（搜索开始时的快照，用于 reset 和 prune_to_path）
    original_cities: Vec<City>,
    /// 当前城池数据（搜索过程中被修改）
    cities: Vec<City>,
    /// 起始城池 ID（玩家城池）
    start_city_id: u32,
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
    /// **初始化流程**：
    /// 1. 将所有城池区域标记为已访问和初始坐标
    /// 2. 将所有己方城池周围可扩展的邻居加入前沿队列
    /// 3. 初始化并查集追踪己方城池连通性
    pub fn new(config: SearchAlgorithmConfig) -> Self {
        let map = config.map;
        let original_cities = config.cities;
        let start_city_id = config.start_city_id;
        let target_city_id = config.target_city_id;

        let mut visited = HashSet::new();
        let mut frontier = BinaryHeap::new();
        let mut frontier_set = HashSet::new();
        let mut initial_city_coords = HashSet::new();

        // 将所有城池的区域坐标添加到初始坐标和已访问集合
        for city in &original_cities {
            for coord in &city.area {
                visited.insert(*coord);
                initial_city_coords.insert(*coord);
            }
        }

        // 将所有己方城池的邻居加入前沿队列（所有己方城池均可扩展）
        for city in &original_cities {
            if city.owner != CityOwner::Player {
                continue;
            }
            for coord in &city.area {
                for neighbor in coord.neighbors() {
                    if !visited.contains(&neighbor) && city.can_expand_to(&neighbor, &map) {
                        if !frontier_set.contains(&neighbor) {
                            let cost = city.expansion_cost();
                            frontier.push(ExpansionCost {
                                cost,
                                coord: neighbor,
                                city_id: city.id,
                            });
                            frontier_set.insert(neighbor);
                        }
                    }
                }
            }
        }

        // 初始化己方城池连通性（并查集）
        let city_union_find = Self::init_city_connectivity(&original_cities);

        Self {
            map,
            original_cities: original_cities.clone(),
            cities: original_cities,
            start_city_id,
            target_city_id,
            state: SearchState {
                visited,
                frontier,
                frontier_set,
                parent_map: HashMap::new(),
                bridge_map: HashMap::new(),
                initial_city_coords,
                expansions: Vec::new(),
                total_cost: 0,
                current_city: 0,
                city_union_find,
            },
            is_complete: false,
            is_success: false,
        }
    }

    /// 初始化己方城池连通性（并查集）
    /// 
    /// 检查所有己方城池之间的初始相邻关系，将相邻的城池合并到同一连通分量。
    fn init_city_connectivity(cities: &[City]) -> UnionFind<u32> {
        let mut uf = UnionFind::new();
        let player_cities: Vec<&City> = cities
            .iter()
            .filter(|c| c.owner == CityOwner::Player)
            .collect();

        for city in &player_cities {
            uf.insert(city.id);
        }
        for i in 0..player_cities.len() {
            for j in (i + 1)..player_cities.len() {
                if player_cities[i].is_adjacent(player_cities[j]) {
                    uf.union(&player_cities[i].id, &player_cities[j].id);
                }
            }
        }
        uf
    }

    /// 执行一次搜索步骤（内部方法）
    /// 
    /// **步骤流程**：
    /// 1. 从前沿队列中取出成本最低的扩展
    /// 2. 跳过已访问的坐标（避免重复处理）
    /// 3. 将坐标标记为已访问，并记录父节点关系
    /// 4. 扩展城池区域到目标坐标
    /// 5. 检查是否与其他己方城池连通（更新并查集，添加新邻居到前沿）
    /// 6. 检查是否与敌方城池连通
    /// 7. 如果连通，执行路径回溯和裁剪
    /// 8. 否则，将新坐标的邻居加入前沿队列
    fn do_step(&mut self) -> Option<ExpansionStep> {
        if self.is_complete {
            return None;
        }

        while let Some(expansion) = self.state.frontier.pop() {
            self.state.frontier_set.remove(&expansion.coord);

            // 跳过已访问的坐标
            if self.state.visited.contains(&expansion.coord) {
                continue;
            }

            // 标记为已访问
            self.state.visited.insert(expansion.coord);

            // 记录父节点关系（用于路径回溯）
            if let Some(city) = self.cities.iter().find(|c| c.id == expansion.city_id) {
                for area_coord in &city.area {
                    if area_coord.distance(&expansion.coord) == 1 {
                        self.state
                            .parent_map
                            .insert(expansion.coord, (*area_coord, expansion.city_id));
                        break;
                    }
                }
            }

            // 扩展城池区域到目标坐标
            {
                let current_city = self
                    .cities
                    .iter_mut()
                    .find(|c| c.id == expansion.city_id)
                    .unwrap();
                current_city.expand_to(&expansion.coord);
            }

            // 使用实时累计成本创建步骤记录
            let step = ExpansionStep {
                coord: expansion.coord,
                city_id: expansion.city_id,
                cost: expansion.cost,
                total_cost: self.state.total_cost + expansion.cost,
            };

            self.state.expansions.push(step.clone());
            self.state.total_cost += expansion.cost;
            self.state.current_city = expansion.city_id;

            // 检查是否与其他己方城池连通，并更新前沿
            self.check_and_merge_ally_cities(expansion.city_id, expansion.coord);

            // 检查连通性（起始城池所属连通分量是否与敌方城池相邻）
            if self.check_connectivity() {
                self.is_complete = true;
                self.is_success = true;
                self.prune_to_path(expansion.coord);
                return Some(step);
            }

            // 将新坐标的邻居加入前沿队列
            {
                let current_city = self
                    .cities
                    .iter()
                    .find(|c| c.id == expansion.city_id)
                    .unwrap();
                for neighbor in expansion.coord.neighbors() {
                    if !self.state.visited.contains(&neighbor)
                        && !self.state.frontier_set.contains(&neighbor)
                        && current_city.can_expand_to(&neighbor, &self.map)
                    {
                        let cost = current_city.expansion_cost();
                        self.state.frontier.push(ExpansionCost {
                            cost,
                            coord: neighbor,
                            city_id: expansion.city_id,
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

    /// 检查并合并己方城池连通性
    ///
    /// 当城池扩展到新坐标后，检查该坐标是否与其他己方城池相邻。
    /// 如果相邻，则合并两个城池的连通分量，并将对方城池的邻居加入前沿。
    fn check_and_merge_ally_cities(&mut self, expanded_city_id: u32, new_coord: HexCoord) {
        for city in &self.cities {
            if city.owner != CityOwner::Player || city.id == expanded_city_id {
                continue;
            }

            // 检查新坐标是否与另一个己方城池相邻
            if new_coord.neighbors().iter().any(|n| city.area.contains(n)) {
                // 尝试合并连通分量
                if self
                    .state
                    .city_union_find
                    .union(&expanded_city_id, &city.id)
                {
                    // 记录跨城池桥接：为对方城池的所有原始地块记录桥接
                    // 当 prune_to_path 回溯到对方城池的任意原始地块时，可通过桥接跳转到新扩张地块
                    // 记录所有原始地块（而非仅相邻地块），因为回溯可能到达对方城池的任意原始地块
                    if let Some(original_city) = self.original_cities.iter().find(|c| c.id == city.id) {
                        for original_coord in &original_city.area {
                            self.state.bridge_map.entry(*original_coord).or_insert((new_coord, expanded_city_id));
                        }
                    }

                    // 合并成功（之前不连通），将对方城池的邻居加入前沿
                    for area_coord in &city.area {
                        for neighbor in area_coord.neighbors() {
                            if !self.state.visited.contains(&neighbor)
                                && !self.state.frontier_set.contains(&neighbor)
                                && city.can_expand_to(&neighbor, &self.map)
                            {
                                let cost = city.expansion_cost();
                                self.state.frontier.push(ExpansionCost {
                                    cost,
                                    coord: neighbor,
                                    city_id: city.id,
                                });
                                self.state.frontier_set.insert(neighbor);
                            }
                        }
                    }
                }
            }
        }
    }

    /// 路径回溯与裁剪（内部方法）
    ///
    /// 当搜索成功时，通过 parent_map 回溯从连通点到起始城池的完整路径，
    /// 然后重新计算路径上每个扩展步骤的正确成本，
    /// 最后裁剪掉所有与连通路径无关的扩展步骤。
    fn prune_to_path(&mut self, connecting_coord: HexCoord) {
        // 回溯路径：从连通点到起始城池
        let mut path_coords = Vec::new();
        let mut current_coord = connecting_coord;

        // 使用 visited 集合防止桥接回溯中的无限循环
        let mut backtrack_visited = HashSet::new();
        loop {
            if !backtrack_visited.insert(current_coord) {
                break; // 防止无限循环
            }
            path_coords.push(current_coord);
            // 优先检查桥接：当回溯经过一个城池的扩展地块时，如果该地块恰好是桥接的目标，
            // 应继续沿 parent_map 回溯；但如果是对方城池的原始地块，则应通过桥接跳转。
            // 因此先检查桥接，再检查 parent_map
            if let Some(&(bridge_coord, _)) = self.state.bridge_map.get(&current_coord) {
                current_coord = bridge_coord;
                continue;
            }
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

        // 恢复城池为原始状态（使用 original_cities 快照）
        for city in &mut self.cities {
            if let Some(original_city) = self.original_cities.iter().find(|c| c.id == city.id) {
                city.area = original_city.area.clone();
            } else {
                let mut area = HashSet::new();
                area.insert(city.center);
                city.area = area;
            }
        }

        // 重新计算路径上每个步骤的成本
        let mut pruned_expansions = Vec::new();
        let mut pruned_total_cost = 0;

        for &coord in &path_coords {
            let city_id = if let Some(&(_, cid)) = self.state.parent_map.get(&coord) {
                cid
            } else {
                continue;
            };

            if let Some(city) = self.cities.iter_mut().find(|c| c.id == city_id) {
                let cost = city.expansion_cost();
                pruned_total_cost += cost;
                city.expand_to(&coord);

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

    /// 检查起始城池所属连通分量是否与目标敌方城池连通
    ///
    /// 遍历所有己方城池，检查是否有任何一个同时满足：
    /// 1. 与目标敌方城池相邻
    /// 2. 与起始城池在同一连通分量中（通过并查集验证）
    fn check_connectivity(&mut self) -> bool {
        let target_city = self
            .cities
            .iter()
            .find(|c| c.id == self.target_city_id)
            .unwrap();

        for city in &self.cities {
            if city.owner != CityOwner::Player {
                continue;
            }
            if city.is_adjacent(target_city) {
                if self
                    .state
                    .city_union_find
                    .connected(&self.start_city_id, &city.id)
                {
                    return true;
                }
            }
        }

        false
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
    fn reset(&mut self) {
        // 恢复原始城池数据
        self.cities = self.original_cities.clone();

        let mut visited = HashSet::new();
        let mut frontier = BinaryHeap::new();
        let mut frontier_set = HashSet::new();
        let mut initial_city_coords = HashSet::new();

        // 将所有城池的区域坐标添加到初始坐标和已访问集合
        for city in &self.cities {
            for coord in &city.area {
                visited.insert(*coord);
                initial_city_coords.insert(*coord);
            }
        }

        // 将所有己方城池的邻居加入前沿队列
        for city in &self.cities {
            if city.owner != CityOwner::Player {
                continue;
            }
            for coord in &city.area {
                for neighbor in coord.neighbors() {
                    if !visited.contains(&neighbor) && city.can_expand_to(&neighbor, &self.map) {
                        if !frontier_set.contains(&neighbor) {
                            let cost = city.expansion_cost();
                            frontier.push(ExpansionCost {
                                cost,
                                coord: neighbor,
                                city_id: city.id,
                            });
                            frontier_set.insert(neighbor);
                        }
                    }
                }
            }
        }

        // 重新初始化连通性
        let city_union_find = Self::init_city_connectivity(&self.cities);

        self.state = SearchState {
            visited,
            frontier,
            frontier_set,
            parent_map: HashMap::new(),
            bridge_map: HashMap::new(),
            initial_city_coords,
            expansions: Vec::new(),
            total_cost: 0,
            current_city: 0,
            city_union_find,
        };
        self.is_complete = false;
        self.is_success = false;
    }
}