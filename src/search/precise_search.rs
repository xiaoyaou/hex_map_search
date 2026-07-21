//! # 精准搜索算法模块
//!
//! 实现基于扩张成本空间的连通性扫描算法，利用动态规划（DP）优化状态空间。
//!
//! ## 核心改进
//! - 使用并查集（UnionFind）追踪玩家城池之间的连通性
//! - 只有当与目标相邻的玩家城池属于起始城池所在连通分量时，才算真正连通
//! - 确保搜索结果满足：起始城池 -> 玩家城池连通域 -> 目标城池

use std::collections::{BinaryHeap, HashMap, HashSet};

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
    initial_city_coords: HashSet<HexCoord>,
    expansions: Vec<ExpansionStep>,
    total_cost: u32,
    current_city: u32,
    city_union_find: UnionFind<u32>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct StateKey {
    city_states: Vec<(HexCoord, usize)>,
}

impl StateKey {
    fn from_cities(cities: &[City]) -> Self {
        let mut city_states: Vec<(HexCoord, usize)> = cities.iter().map(|c| (c.center, c.size())).collect();
        city_states.sort();
        Self { city_states }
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
            initial_city_coords,
            expansions: Vec::new(),
            total_cost: 0,
            current_city: 0,
            city_union_find,
        };

        let mut dp_states = HashMap::new();
        let initial_key = StateKey::from_cities(&initial_state.cities);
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

    fn update_city_connectivity(state: &mut SearchState, expanded_city_id: u32, new_coord: &HexCoord) {
        for city in &state.cities {
            if city.owner != CityOwner::Player || city.id == expanded_city_id {
                continue;
            }

            if new_coord.neighbors().iter().any(|n| city.area.contains(n)) {
                state.city_union_find.union(&expanded_city_id, &city.id);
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

        loop {
            path_coords.push(current_coord);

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

        if let Some(city) = self.current_state.cities.iter().find(|c| self.start_city_id == c.id) {
            if let Some(&coord) = city.area.iter().find(|coord| coord.neighbors().iter().any(|n| target_city.area.contains(n))) {
                return coord;
            }
        }

        for city in &self.current_state.cities {
            if city.owner != CityOwner::Player {
                continue;
            }

            let mut is_connected_to_start = false;
            if self.current_state.city_union_find.connected(&self.start_city_id, &city.id) {
                is_connected_to_start = true;
                break;
            }

            if is_connected_to_start {
                if let Some(&coord) = city.area.iter().find(|coord| coord.neighbors().iter().any(|n| target_city.area.contains(n))) {
                    return coord;
                }
            }
        }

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

            let state_key = StateKey::from_cities(&state.cities);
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

                Self::update_city_connectivity(&mut new_state, city_id, &target_coord);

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

                let new_state_key = StateKey::from_cities(&new_state.cities);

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
            initial_city_coords,
            expansions: Vec::new(),
            total_cost: 0,
            current_city: 0,
            city_union_find,
        };

        let mut dp_states = HashMap::new();
        let initial_key = StateKey::from_cities(&initial_state.cities);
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