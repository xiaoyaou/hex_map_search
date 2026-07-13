//! # 地图数据模块
//!
//! 定义游戏地图的数据结构和操作方法，包括地块类型、地图单元格和地图管理。
//!
//! ## 核心数据结构
//! - `CellType`: 地块类型枚举（空白、山脉、城池中心、城池区域）
//! - `MapCell`: 单个地块的数据
//! - `GameMap`: 整个地图的管理器

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::city::manager::CityOwner;
use crate::hex::HexCoord;
use crate::hex::coordinates::HexGrid;

/// 地块类型枚举
///
/// 定义地图中每个六边形地块的类型，决定地块的行为和渲染颜色。
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum CellType {
    /// 空白地块（可通行、可建造）
    Empty,
    /// 山脉地块（障碍物，不可通行）
    Mountain,
    /// 城池中心点（不可破坏，属于某一城池）
    CityCenter,
    /// 城池区域地块（属于某一城池的扩展区域）
    CityArea,
}

/// 地图单元格数据
///
/// 存储单个六边形地块的完整信息，包括坐标、类型和所属城池。
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct MapCell {
    /// 地块的六边形坐标
    pub coord: HexCoord,
    /// 地块类型（空白、山脉、城池中心、城池区域）
    pub cell_type: CellType,
    /// 所属城池 ID（None 表示无归属）
    pub city_id: Option<u32>,
}

impl Default for MapCell {
    /// 创建默认的空白地块
    fn default() -> Self {
        Self {
            coord: HexCoord::new(0, 0),
            cell_type: CellType::Empty,
            city_id: None,
        }
    }
}

impl MapCell {
    /// 创建新的地图单元格
    ///
    /// 默认初始化为空白地块，无所属城池。
    pub fn new(coord: HexCoord) -> Self {
        Self {
            coord,
            cell_type: CellType::Empty,
            city_id: None,
        }
    }

    /// 检查地块是否可通行
    ///
    /// 当前只有山脉地块不可通行，其他类型均可通行。
    pub fn is_walkable(&self) -> bool {
        self.cell_type != CellType::Mountain
    }
}

/// 游戏地图管理器
///
/// 管理整个六边形地图的数据，包括所有地块的状态和操作方法。
/// 使用 HashMap 存储地块，支持 O(1) 时间复杂度的坐标查询。
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct GameMap {
    /// 地图半径（从中心到边缘的最大距离）
    radius: i32,
    /// 所有地块的存储（坐标 -> 地块数据）
    cells: HashMap<HexCoord, MapCell>,
}

impl GameMap {
    /// 创建新的游戏地图
    ///
    /// 参数：
    /// - radius: 地图半径，决定地图中六边形格子的总数
    ///
    /// 初始化时会创建所有有效的六边形地块，默认状态为空白。
    pub fn new(radius: i32) -> Self {
        let mut cells = HashMap::new();
        for coord in HexCoord::all_hexes(radius) {
            cells.insert(coord, MapCell::new(coord));
        }
        Self { radius, cells }
    }

    /// 获取地图半径
    pub fn radius(&self) -> i32 {
        self.radius
    }

    /// 获取指定坐标的地块数据（不可变）
    ///
    /// 返回 Option<&MapCell>，如果坐标无效则返回 None。
    pub fn get_cell(&self, coord: &HexCoord) -> Option<&MapCell> {
        self.cells.get(coord)
    }

    /// 获取指定坐标的地块数据（可变）
    ///
    /// 返回 Option<&mut MapCell>，如果坐标无效则返回 None。
    pub fn get_cell_mut(&mut self, coord: &HexCoord) -> Option<&mut MapCell> {
        self.cells.get_mut(coord)
    }

    /// 设置指定坐标的地块类型
    ///
    /// 参数：
    /// - coord: 目标坐标
    /// - cell_type: 新的地块类型
    ///
    /// 如果坐标无效，操作将被忽略。
    pub fn set_cell_type(&mut self, coord: &HexCoord, cell_type: CellType) {
        if let Some(cell) = self.cells.get_mut(coord) {
            cell.cell_type = cell_type;
        }
    }

    /// 设置指定坐标的所属城池 ID
    ///
    /// 参数：
    /// - coord: 目标坐标
    /// - city_id: 城池 ID（None 表示取消归属）
    ///
    /// 如果坐标无效，操作将被忽略。
    pub fn set_city_id(&mut self, coord: &HexCoord, city_id: Option<u32>) {
        if let Some(cell) = self.cells.get_mut(coord) {
            cell.city_id = city_id;
        }
    }

    /// 设置或清除山脉地块
    ///
    /// 参数：
    /// - coord: 目标坐标
    /// - is_mountain: true 设置为山脉，false 清除为空白
    ///
    /// 设置山脉时会自动清除所属城池信息。
    pub fn set_mountain(&mut self, coord: &HexCoord, is_mountain: bool) {
        if let Some(cell) = self.cells.get_mut(coord) {
            if is_mountain {
                cell.cell_type = CellType::Mountain;
                cell.city_id = None;
            } else {
                cell.cell_type = CellType::Empty;
            }
        }
    }

    /// 检查指定坐标是否为山脉
    pub fn is_mountain(&self, coord: &HexCoord) -> bool {
        self.cells
            .get(coord)
            .is_some_and(|cell| cell.cell_type == CellType::Mountain)
    }

    /// 检查指定坐标是否为城池中心
    pub fn is_city_center(&self, coord: &HexCoord) -> bool {
        self.cells
            .get(coord)
            .is_some_and(|cell| cell.cell_type == CellType::CityCenter)
    }

    /// 重置地块为空白（保留城池中心）
    ///
    /// **关键逻辑**：城池中心点受到保护，不会被重置。
    /// 其他类型的地块（山脉、城池区域）将被重置为空白。
    ///
    /// 此方法用于实现 ResetCell 功能。
    pub fn reset_cell(&mut self, coord: &HexCoord) {
        if let Some(cell) = self.cells.get_mut(coord)
            && cell.cell_type != CellType::CityCenter {
                cell.cell_type = CellType::Empty;
                cell.city_id = None;
            }
    }

    /// 获取所有地块的不可变引用
    pub fn cells(&self) -> &HashMap<HexCoord, MapCell> {
        &self.cells
    }

    /// 获取所有地块的可变引用
    pub fn cells_mut(&mut self) -> &mut HashMap<HexCoord, MapCell> {
        &mut self.cells
    }

    /// 获取指定坐标的可通行邻居
    ///
    /// 返回所有在地图范围内且不是山脉的邻居坐标。
    /// 应用场景：搜索算法中的邻居扩展。
    pub fn get_walkable_neighbors(&self, coord: &HexCoord) -> Vec<HexCoord> {
        coord
            .neighbors()
            .into_iter()
            .filter(|c| self.cells.get(c).is_some_and(|cell| cell.is_walkable()))
            .collect()
    }
}

/// 地图资源 - 存储游戏地图和六边形网格信息
#[derive(Resource)]
pub struct GameMapResource {
    /// 游戏地图数据（地块类型、城池归属）
    pub map: GameMap,
    /// 六边形网格（坐标转换、遍历）
    pub grid: HexGrid,
}

#[derive(Serialize, Deserialize)]
pub struct SaveData {
    pub map_radius: i32,
    pub min_city_distance: i32,
    pub max_expansion_radius: i32,
    pub cells: Vec<(HexCoord, CellType, Option<u32>)>,
    pub cities: Vec<CitySaveData>,
}

#[derive(Serialize, Deserialize)]
pub struct CitySaveData {
    pub id: u32,
    pub owner: CityOwner,
    pub center: HexCoord,
    pub area: Vec<HexCoord>,
    pub max_expansion_radius: i32,
}
