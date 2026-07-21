//! # 精准搜索算法模块
//!
//! 实现基于扩张成本空间的连通性扫描算法，利用动态规划（DP）优化状态空间。
//!
//! ## 核心改进
//! - 使用并查集（UnionFind）追踪玩家城池之间的连通性
//! - 只有当与目标相邻的玩家城池属于起始城池所在连通分量时，才算真正连通
//! - 确保搜索结果满足：起始城池 -> 玩家城池连通域 -> 目标城池

use std::collections::{BinaryHeap, HashMap, HashSet};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::city::manager::{City, CityOwner};
use crate::hex::coordinates::HexCoord;
use crate::map::data::GameMap;
use super::interface::{ExpansionStep, SearchAlgorithm, SearchAlgorithmConfig, SearchVisualizationState};
use super::union_find::UnionFind;

#[derive(Clone, Debug)]
struct SearchState {
    cities: Vec<City>,
    visited: HashSet<HexCoord>,
    frontier: HashSet<HexCoord>,
    parent_map: HashMap<HexCoord, (HexCoord, u32)>,
    /// 跨城池桥接：当两个城池因扩张而连通时，记录对方城池的原始地块到扩张地块的桥接
    bridge_map: HashMap<HexCoord, (HexCoord, u32)>,
    initial_city_coords: HashSet<HexCoord>,
    expansions: Vec<ExpansionStep>,
    total_cost: u32,
    current_city: u32,
    city_union_find: UnionFind<u32>,
}

/// DP 状态键
///
/// 使用城池中心坐标和区域哈希值来唯一标识状态。
/// 相比仅使用 `(center, size)`，增加了区域形状的哈希，
/// 避免不同形状但相同规模的城池被错误地视为等价状态。
/// 
/// 同时包含城池连通性哈希，避免不同连通分量结构的状态被错误剪枝。
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct StateKey {
    city_states: Vec<(HexCoord, u64)>,
    /// 城池连通性哈希（基于并查集的连通分量），确保不同连通结构的状态不会被 DP 错误剪枝
    connectivity_hash: u64,
}

impl StateKey {
    fn from_cities(cities: &[City]) -> Self {
        let mut city_states: Vec<(HexCoord, u64)> = cities
            .iter()
            .map(|c| {
                // 对城池区域排序后哈希，确保相同形状产生相同哈希值
                let mut area: Vec<HexCoord> = c.area.iter().cloned().collect();
                area.sort();
                let mut hasher = DefaultHasher::new();
                area.hash(&mut hasher);
                (c.center, hasher.finish())
            })
            .collect();
        city_states.sort_by_key(|(center, _)| *center);
        Self { city_states, connectivity_hash: 0 }
    }

    fn from_cities_and_uf(cities: &[City], uf: &UnionFind<u32>) -> Self {
        let mut key = Self::from_cities(cities);
        // 克隆并查集以计算连通性哈希（connected 需要 &mut self 进行路径压缩）
        let mut uf_clone = uf.clone();
        key.connectivity_hash = Self::compute_connectivity_hash(cities, &mut uf_clone);
        key
    }

    /// 计算城池连通性哈希：将己方城池按连通分量分组，排序后哈希
    fn compute_connectivity_hash(cities: &[City], uf: &mut UnionFind<u32>) -> u64 {
        use std::collections::HashSet;
        let player_ids: Vec<u32> = cities
            .iter()
            .filter(|c| c.owner == CityOwner::Player)
            .map(|c| c.id)
            .collect();

        let mut visited = HashSet::new();
        let mut components: Vec<Vec<u32>> = Vec::new();

        for &id in &player_ids {
            if visited.contains(&id) {
                continue;
            }
            let mut component: Vec<u32> = player_ids
                .iter()
                .filter(|&&other| uf.connected(&id, &other))
                .cloned()
                .collect();
            component.sort();
            for &cid in &component {
                visited.insert(cid);
            }
            components.push(component);
        }
        components.sort();

        let mut hasher = DefaultHasher::new();
        components.hash(&mut hasher);
        hasher.finish()
    }
}

#[derive(Debug)]
struct SearchNode {
    total_cost: u32,
    state: SearchState,
}

impl Ord for SearchNode {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.total_cost.cmp(&self.total_cost)
    }
}

impl PartialOrd for SearchNode {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for SearchNode {
    fn eq(&self, other: &Self) -> bool {
        self.total_cost == other.total_cost
    }
}

impl Eq for SearchNode {}

pub struct PreciseSearch {
    map: GameMap,
    original_cities: Vec<City>,
    start_city_id: u32,
    target_city_id: u32,
    current_state: SearchState,
    priority_queue: BinaryHeap<SearchNode>,
    dp_states: HashMap<StateKey, u32>,
    is_complete: bool,
    is_success: bool,
    is_first_step: bool,
}

impl PreciseSearch {
    pub fn new(config: SearchAlgorithmConfig) -> Self {
        let map = config.map;
        let original_cities = config.cities;
        let start_city_id = config.start_city_id;
        let target_city_id = config.target_city_id;

        let (visited, frontier, initial_city_coords) = Self::init_state_data(&original_cities, &map);
        let city_union_find = Self::init_city_connectivity(&original_cities);

        let initial_state = SearchState {
            cities: original_cities.clone(),
            visited,
            frontier,
            parent_map: HashMap::new(),
            bridge_map: HashMap::new(),
            initial_city_coords,
            expansions: Vec::new(),
            total_cost: 0,
            current_city: 0,
            city_union_find,
        };

        let mut dp_states = HashMap::new();
        let initial_key = StateKey::from_cities_and_uf(&initial_state.cities, &initial_state.city_union_find);
        dp_states.insert(initial_key, 0);

        let mut priority_queue = BinaryHeap::new();
        priority_queue.push(SearchNode {
            total_cost: 0,
            state: initial_state.clone(),
        });

        Self {
            map,
            original_cities,
            start_city_id,
            target_city_id,
            current_state: initial_state,
            priority_queue,
            dp_states,
            is_complete: false,
            is_success: false,
            is_first_step: true,
        }
    }

    fn init_state_data(cities: &[City], map: &GameMap) -> (HashSet<HexCoord>, HashSet<HexCoord>, HashSet<HexCoord>) {
        let mut visited = HashSet::new();
        let mut frontier = HashSet::new();
        let mut initial_city_coords = HashSet::new();

        for city in cities {
            for coord in &city.area {
                visited.insert(*coord);
                initial_city_coords.insert(*coord);
            }
        }

        for city in cities {
            if city.owner == CityOwner::Player {
                for coord in &city.area {
                    for neighbor in coord.neighbors() {
                        if !visited.contains(&neighbor) && city.can_expand_to(&neighbor, map) {
                            frontier.insert(neighbor);
                        }
                    }
                }
            }
        }

        (visited, frontier, initial_city_coords)
    }

    fn init_city_connectivity(cities: &[City]) -> UnionFind<u32> {
        let mut uf = UnionFind::new();

        let player_cities: Vec<&City> = cities.iter().filter(|c| c.owner == CityOwner::Player).collect();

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

    fn check_connectivity(state: &mut SearchState, target_city_id: u32, start_city_id: u32) -> bool {
        let target_city = state.cities.iter().find(|c| c.id == target_city_id).unwrap();

        for city in &state.cities {
            if city.owner != CityOwner::Player {
                continue;
            }

            if city.is_adjacent(target_city) {
                if state.city_union_find.connected(&start_city_id, &city.id) {
                    return true;
                }
            }
        }

        false
    }

    fn update_city_connectivity(
        state: &mut SearchState,
        expanded_city_id: u32,
        new_coord: &HexCoord,
        original_cities: &[City],
    ) {
        for city in &state.cities {
            if city.owner != CityOwner::Player || city.id == expanded_city_id {
                continue;
            }

            if new_coord.neighbors().iter().any(|n| city.area.contains(n)) {
                if state.city_union_find.union(&expanded_city_id, &city.id) {
                    // 记录跨城池桥接：为对方城池的所有原始地块记录桥接
                    // 当 prune_to_path 回溯到对方城池的任意原始地块时，可通过桥接跳转到新扩张地块
                    if let Some(original_city) = original_cities.iter().find(|c| c.id == city.id) {
                        for original_coord in &original_city.area {
                            state.bridge_map.entry(*original_coord).or_insert((*new_coord, expanded_city_id));
                        }
                    }
                }
            }
        }
    }

    fn generate_expansion_candidates(&self, state: &mut SearchState) -> Vec<(HexCoord, usize, u32)> {
        let mut candidates = Vec::new();

        for (city_idx, city) in state.cities.iter().enumerate() {
            if city.owner != CityOwner::Player {
                continue;
            }

            for coord in &city.area {
                for neighbor in coord.neighbors() {
                    if !state.visited.contains(&neighbor)
                        && city.can_expand_to(&neighbor, &self.map) {
                        let cost = city.expansion_cost();
                        candidates.push((neighbor, city_idx, cost));
                    }
                }
            }
        }

        candidates
    }

    fn update_frontier(frontier: &mut HashSet<HexCoord>, visited: &HashSet<HexCoord>, city: &City, map: &GameMap) {
        frontier.retain(|c| !visited.contains(c));

        for coord in &city.area {
            for neighbor in coord.neighbors() {
                if !visited.contains(&neighbor) && city.can_expand_to(&neighbor, map) {
                    frontier.insert(neighbor);
                }
            }
        }
    }

    fn prune_to_path(&mut self, connecting_coord: HexCoord) {
        let mut path_coords = Vec::new();
        let mut current_coord = connecting_coord;

        // 使用 visited 集合防止桥接回溯中的无限循环
        let mut backtrack_visited = HashSet::new();
        loop {
            if !backtrack_visited.insert(current_coord) {
                break; // 防止无限循环
            }
            path_coords.push(current_coord);

            // 优先检查桥接：当回溯经过对方城池的原始地块时，通过桥接跳转到扩张地块
            if let Some(&(bridge_coord, _)) = self.current_state.bridge_map.get(&current_coord) {
                current_coord = bridge_coord;
                continue;
            }
            match self.current_state.parent_map.get(&current_coord) {
                Some(&(parent_coord, _)) => {
                    current_coord = parent_coord;
                }
                None => {
                    break;
                }
            }
        }

        path_coords.reverse();

        for city in self.current_state.cities.iter_mut() {
            if let Some(original_city) = self.original_cities.iter().find(|c| c.id == city.id) {
                city.area = original_city.area.clone();
            } else {
                let mut area = HashSet::new();
                area.insert(city.center);
                city.area = area;
            }
        }

        let mut pruned_expansions = Vec::new();
        let mut pruned_total_cost = 0;

        for &coord in &path_coords {
            let city_id = if let Some(&(_, cid)) = self.current_state.parent_map.get(&coord) {
                cid
            } else {
                continue;
            };

            if let Some(city) = self.current_state.cities.iter_mut().find(|c| c.id == city_id) {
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

        self.current_state.expansions = pruned_expansions;
        self.current_state.total_cost = pruned_total_cost;

        let mut path_visited = HashSet::new();
        for city in &self.current_state.cities {
            for coord in &city.area {
                path_visited.insert(*coord);
            }
        }
        self.current_state.visited = path_visited;
        self.current_state.frontier.clear();
    }

    fn find_connecting_coord(&mut self) -> HexCoord {
        let target_city = self.current_state.cities.iter().find(|c| c.id == self.target_city_id).unwrap();

        // 遍历所有己方城池，找到同时满足以下条件的城池：
        // 1. 与起始城池在同一连通分量中
        // 2. 与目标敌方城池相邻
        for city in &self.current_state.cities {
            if city.owner != CityOwner::Player {
                continue;
            }

            if !self.current_state.city_union_find.connected(&self.start_city_id, &city.id) {
                continue;
            }

            // 优先选择有 parent_map 记录的地块（扩展地块），确保回溯路径可追溯
            if let Some(&coord) = city.area.iter().find(|coord| {
                coord.neighbors().iter().any(|n| target_city.area.contains(n))
                    && self.current_state.parent_map.contains_key(coord)
            }) {
                return coord;
            }

            // 回退：选择任意与目标相邻的地块（可能是原始地块，通过桥接回溯）
            if let Some(&coord) = city.area.iter().find(|coord| {
                coord.neighbors().iter().any(|n| target_city.area.contains(n))
            }) {
                return coord;
            }
        }

        // 最终回退：返回最后一个扩展坐标
        self.current_state.expansions.last().map(|e| e.coord).unwrap_or(HexCoord::new(0, 0))
    }

    fn do_step(&mut self) -> Option<ExpansionStep> {
        if self.is_complete {
            return None;
        }

        if self.is_first_step {
            self.is_first_step = false;

            if Self::check_connectivity(&mut self.current_state, self.target_city_id, self.start_city_id) {
                self.is_complete = true;
                self.is_success = true;
                return None;
            }
        }

        while let Some(node) = self.priority_queue.pop() {
            let mut state = node.state;

            let state_key = StateKey::from_cities_and_uf(&state.cities, &state.city_union_find);
            if let Some(&recorded_cost) = self.dp_states.get(&state_key) {
                if node.total_cost > recorded_cost {
                    continue;
                }
            }

            if Self::check_connectivity(&mut state, self.target_city_id, self.start_city_id) {
                self.current_state = state;
                self.is_complete = true;
                self.is_success = true;

                let connecting_coord = self.find_connecting_coord();
                self.prune_to_path(connecting_coord);
                return None;
            }

            let candidates = self.generate_expansion_candidates(&mut state);

            for (target_coord, city_idx, cost) in candidates {
                let mut new_state = state.clone();

                {
                    let city = &mut new_state.cities[city_idx];
                    city.expand_to(&target_coord);
                }

                let city = &new_state.cities[city_idx];
                let city_id = city.id;

                let parent_coord = city.area
                    .iter()
                    .find(|&&c| c.distance(&target_coord) == 1 && c != target_coord)
                    .copied()
                    .unwrap_or(city.center);

                new_state.parent_map.insert(target_coord, (parent_coord, city_id));
                new_state.visited.insert(target_coord);

                Self::update_city_connectivity(&mut new_state, city_id, &target_coord, &self.original_cities);

                let new_city_ref = &new_state.cities[city_idx];
                Self::update_frontier(&mut new_state.frontier, &new_state.visited, new_city_ref, &self.map);

                let new_total_cost = node.total_cost + cost;

                let step = ExpansionStep {
                    coord: target_coord,
                    city_id,
                    cost,
                    total_cost: new_total_cost,
                };
                new_state.expansions.push(step.clone());
                new_state.total_cost = new_total_cost;
                new_state.current_city = city_id;

                let new_state_key = StateKey::from_cities_and_uf(&new_state.cities, &new_state.city_union_find);

                match self.dp_states.get(&new_state_key) {
                    Some(&existing_cost) => {
                        if new_total_cost < existing_cost {
                            self.dp_states.insert(new_state_key, new_total_cost);
                            self.priority_queue.push(SearchNode {
                                total_cost: new_total_cost,
                                state: new_state.clone(),
                            });
                        }
                    }
                    None => {
                        self.dp_states.insert(new_state_key, new_total_cost);
                        self.priority_queue.push(SearchNode {
                            total_cost: new_total_cost,
                            state: new_state.clone(),
                        });
                    }
                }

                self.current_state = new_state;

                return Some(step);
            }
        }

        self.is_complete = true;
        self.is_success = false;
        None
    }
}

impl SearchAlgorithm for PreciseSearch {
    fn name(&self) -> &str {
        "精准搜索"
    }

    fn description(&self) -> &str {
        "基于扩张成本空间的动态规划搜索，通过状态空间遍历找到全局最优解。使用并查集验证玩家城池连通性，确保搜索结果满足起始城池到目标城池的完整连通路径。"
    }

    fn step(&mut self) -> Option<ExpansionStep> {
        self.do_step()
    }

    fn is_complete(&self) -> bool {
        self.is_complete
    }

    fn is_success(&self) -> bool {
        self.is_success
    }

    fn visualization_state(&self) -> SearchVisualizationState {
        SearchVisualizationState {
            visited: self.current_state.visited.clone(),
            frontier: self.current_state.frontier.clone(),
            initial_city_coords: self.current_state.initial_city_coords.clone(),
            expansions: self.current_state.expansions.clone(),
            total_cost: self.current_state.total_cost,
            current_city: self.current_state.current_city,
            is_complete: self.is_complete,
        }
    }

    fn get_result(&self) -> Option<(Vec<ExpansionStep>, u32)> {
        if self.is_success {
            Some((self.current_state.expansions.clone(), self.current_state.total_cost))
        } else {
            None
        }
    }

    fn get_cities(&self) -> &[City] {
        &self.current_state.cities
    }

    fn reset(&mut self) {
        let (visited, frontier, initial_city_coords) = Self::init_state_data(&self.original_cities, &self.map);
        let city_union_find = Self::init_city_connectivity(&self.original_cities);

        let initial_state = SearchState {
            cities: self.original_cities.clone(),
            visited,
            frontier,
            parent_map: HashMap::new(),
            bridge_map: HashMap::new(),
            initial_city_coords,
            expansions: Vec::new(),
            total_cost: 0,
            current_city: 0,
            city_union_find,
        };

        let mut dp_states = HashMap::new();
        let initial_key = StateKey::from_cities_and_uf(&initial_state.cities, &initial_state.city_union_find);
        dp_states.insert(initial_key, 0);

        let mut priority_queue = BinaryHeap::new();
        priority_queue.push(SearchNode {
            total_cost: 0,
            state: initial_state.clone(),
        });

        self.current_state = initial_state;
        self.priority_queue = priority_queue;
        self.dp_states = dp_states;
        self.is_complete = false;
        self.is_success = false;
        self.is_first_step = true;
    }
}