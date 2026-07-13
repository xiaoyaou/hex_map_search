//! # 城池系统模块
//!
//! 实现城池的管理逻辑，包括城池创建、扩展、删除和归属判断。
//!
//! ## 核心功能
//! - 城池创建（带距离限制验证）
//! - 城池区域扩展（带距离和地形限制）
//! - 城池删除（清理所有区域）
//! - 坐标归属查询（判断坐标属于哪个城池）
//!
//! ## 关键约束
//! - 城池之间的最小距离限制（默认5格）
//! - 城池最大扩展半径（默认5格）
//! - 城池中心点不可删除或重置

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::hex::HexCoord;
use crate::map::GameMap;

/// 城池所有者枚举
///
/// 区分玩家城池和敌方城池，影响渲染颜色和搜索逻辑。
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum CityOwner {
    /// 玩家城池（己方）
    Player,
    /// 敌方城池（目标）
    Enemy,
}

/// 城池数据结构
///
/// 存储单个城池的完整信息，包括中心坐标、区域范围和扩展限制。
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct City {
    /// 城池唯一标识符
    pub id: u32,
    /// 城池所有者（玩家/敌方）
    pub owner: CityOwner,
    /// 城池中心坐标（不可移动）
    pub center: HexCoord,
    /// 城池区域内的所有坐标（包含中心）
    pub area: HashSet<HexCoord>,
    /// 最大扩展半径（从中心到最远区域的距离）
    pub max_expansion_radius: i32,
}

impl City {
    /// 创建新的城池
    ///
    /// 参数：
    /// - id: 城池唯一标识符
    /// - owner: 城池所有者
    /// - center: 城池中心坐标
    /// - max_expansion_radius: 最大扩展半径
    ///
    /// 初始时城池区域只包含中心点。
    pub fn new(id: u32, owner: CityOwner, center: HexCoord, max_expansion_radius: i32) -> Self {
        let mut area = HashSet::new();
        area.insert(center);
        Self {
            id,
            owner,
            center,
            area,
            max_expansion_radius,
        }
    }

    /// 获取城池规模（区域内地块数量）
    pub fn size(&self) -> usize {
        self.area.len()
    }

    /// 计算扩展成本
    ///
    /// **成本公式**：线性增长，当前规模 * 10
    ///
    /// 城池规模越大，扩展成本越高，体现资源管理策略。
    pub fn expansion_cost(&self) -> u32 {
        (self.size() as u32) * 10
    }

    /// 检查是否可以扩展到指定坐标
    ///
    /// **扩展条件**（必须全部满足）：
    /// 1. 目标坐标不在当前城池区域内
    /// 2. 目标坐标不是山脉
    /// 3. 目标坐标在最大扩展半径范围内
    /// 4. 目标坐标与当前城池区域相邻（至少有一个邻居在城池区域内）
    ///
    /// 参数：
    /// - coord: 目标扩展坐标
    /// - map: 游戏地图（用于检查地形）
    pub fn can_expand_to(&self, coord: &HexCoord, map: &GameMap) -> bool {
        if self.area.contains(coord) {
            return false;
        }
        if map.is_mountain(coord) {
            return false;
        }
        if self.center.distance(coord) > self.max_expansion_radius {
            return false;
        }
        coord.neighbors().iter().any(|n| self.area.contains(n))
    }

    /// 扩展城池到指定坐标
    ///
    /// 将目标坐标添加到城池区域中。
    /// 返回值：true 表示扩展成功，false 表示坐标已在区域内。
    pub fn expand_to(&mut self, coord: &HexCoord) -> bool {
        if !self.area.contains(coord) {
            self.area.insert(*coord);
            true
        } else {
            false
        }
    }

    /// 检查两个城池是否相邻
    ///
    /// 遍历当前城池的所有区域坐标，检查是否有邻居属于另一个城池。
    ///
    /// 应用场景：搜索算法中判断连通性。
    pub fn is_adjacent(&self, other: &City) -> bool {
        for hex in &self.area {
            for neighbor in hex.neighbors() {
                if other.area.contains(&neighbor) {
                    return true;
                }
            }
        }
        false
    }
}

/// 城池系统管理器
///
/// 管理所有城池的创建、删除、查询和扩展操作，维护全局城池数据。
pub struct CityManager {
    /// 所有城池的存储（ID -> 城池数据）
    cities: HashMap<u32, City>,
    /// 下一个可用的城池 ID（自增）
    next_id: u32,
    /// 城池之间的最小距离限制（默认5格）
    pub min_distance: i32,
}

impl CityManager {
    /// 创建新的城池系统
    ///
    /// 参数：
    /// - min_distance: 城池之间的最小距离限制
    pub fn new(min_distance: i32) -> Self {
        Self {
            cities: HashMap::new(),
            next_id: 1,
            min_distance,
        }
    }

    /// 获取所有城池的不可变引用
    pub fn cities(&self) -> &HashMap<u32, City> {
        &self.cities
    }

    /// 获取所有城池的可变引用
    pub fn cities_mut(&mut self) -> &mut HashMap<u32, City> {
        &mut self.cities
    }

    /// 根据 ID 获取城池（不可变）
    pub fn get_city(&self, id: u32) -> Option<&City> {
        self.cities.get(&id)
    }

    /// 根据 ID 获取城池（可变）
    pub fn get_city_mut(&mut self, id: u32) -> Option<&mut City> {
        self.cities.get_mut(&id)
    }

    /// 创建新的城池
    ///
    /// **创建条件**：新城池的中心坐标必须与所有现有城池的中心距离 >= min_distance
    ///
    /// 参数：
    /// - owner: 城池所有者
    /// - center: 城池中心坐标
    /// - max_expansion_radius: 最大扩展半径
    ///
    /// 返回值：成功返回城池 ID，失败（距离不足）返回 None。
    pub fn add_city(
        &mut self,
        owner: CityOwner,
        center: HexCoord,
        max_expansion_radius: i32,
    ) -> Option<u32> {
        for city in self.cities.values() {
            if city.center.distance(&center) < self.min_distance {
                return None;
            }
        }
        let id = self.next_id;
        self.next_id += 1;
        self.cities
            .insert(id, City::new(id, owner, center, max_expansion_radius));
        Some(id)
    }

    /// 删除指定 ID 的城池
    ///
    /// 返回被删除的城池数据（如果存在）。
    pub fn remove_city(&mut self, id: u32) -> Option<City> {
        self.cities.remove(&id)
    }

    /// 根据坐标获取城池（检查是否为城池中心）
    ///
    /// 返回值：如果坐标是某个城池的中心，返回该城池引用；否则返回 None。
    pub fn get_city_at(&self, coord: &HexCoord) -> Option<&City> {
        self.cities.values().find(|city| city.center == *coord)
    }

    /// 根据坐标获取城池（检查是否在城池区域内）
    ///
    /// 返回值：如果坐标在某个城池的区域内（包括中心），返回该城池引用；否则返回 None。
    pub fn get_city_at_area(&self, coord: &HexCoord) -> Option<&City> {
        self.cities.values().find(|city| city.area.contains(coord))
    }

    /// 根据坐标获取城池 ID（检查是否为城池中心）
    ///
    /// 返回值：如果坐标是某个城池的中心，返回城池 ID；否则返回 None。
    pub fn get_city_id_at(&self, coord: &HexCoord) -> Option<u32> {
        self.cities
            .values()
            .find(|city| city.center == *coord)
            .map(|c| c.id)
    }

    /// 获取所有玩家城池
    pub fn get_player_cities(&self) -> Vec<&City> {
        self.cities
            .values()
            .filter(|c| c.owner == CityOwner::Player)
            .collect()
    }

    /// 获取所有敌方城池
    pub fn get_enemy_cities(&self) -> Vec<&City> {
        self.cities
            .values()
            .filter(|c| c.owner == CityOwner::Enemy)
            .collect()
    }

    /// 从城池区域中移除指定坐标（非中心点）
    ///
    /// **关键逻辑**：城池中心点受到保护，不会被移除。
    /// 只有非中心点的区域坐标可以被移除。
    ///
    /// 返回值：true 表示成功移除，false 表示坐标不在任何城池区域或为中心点。
    pub fn remove_area_cell(&mut self, coord: &HexCoord) -> bool {
        for city in self.cities.values_mut() {
            if city.area.contains(coord) && *coord != city.center {
                city.area.remove(coord);
                return true;
            }
        }
        false
    }

    /// 根据城池系统更新地图数据
    ///
    /// **更新流程**：
    /// 1. 清除所有地块的城池归属（山脉除外）
    /// 2. 根据每个城池的区域更新地图地块类型和归属
    ///
    /// 此方法用于加载地图或重建地图状态时同步城池数据到地图。
    pub fn update_map(&self, map: &mut GameMap) {
        for cell in map.cells_mut().values_mut() {
            cell.city_id = None;
            cell.cell_type = match cell.cell_type {
                crate::map::CellType::Mountain => crate::map::CellType::Mountain,
                _ => crate::map::CellType::Empty,
            };
        }

        for city in self.cities.values() {
            for coord in &city.area {
                if let Some(cell) = map.get_cell_mut(coord) {
                    cell.city_id = Some(city.id);
                    cell.cell_type = if *coord == city.center {
                        crate::map::CellType::CityCenter
                    } else {
                        crate::map::CellType::CityArea
                    };
                }
            }
        }
    }
}

/// 城池管理器资源 - 管理所有城池数据
#[derive(Resource)]
pub struct CityManagerResource {
    pub manager: CityManager,
}
