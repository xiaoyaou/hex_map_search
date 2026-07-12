//! # 六边形坐标系统模块
//!
//! 实现六边形网格的轴向坐标系统（Axial Coordinates），支持坐标转换、距离计算和邻居查询。
//!
//! ## 坐标系统说明
//! 使用轴向坐标（q, r）表示六边形网格中的位置，第三个坐标 s = -q - r（立方体坐标）用于计算。
//! 这种坐标系统具有以下优点：
//! - 坐标转换简单高效
//! - 距离计算公式简洁
//! - 邻居查询只需固定偏移量

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// 六边形轴向坐标
/// 
/// 使用轴向坐标系统（Axial Coordinates），包含两个坐标分量：
/// - q: 列坐标（水平方向）
/// - r: 行坐标（倾斜方向）
/// 
/// 第三个坐标 s 可通过 `s()` 方法计算：s = -q - r
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Debug)]
pub struct HexCoord {
    /// 列坐标（水平方向）
    pub q: i32,
    /// 行坐标（倾斜方向）
    pub r: i32,
}

impl HexCoord {
    /// 创建新的六边形坐标
    pub fn new(q: i32, r: i32) -> Self {
        Self { q, r }
    }

    /// 计算立方体坐标的第三个分量 s = -q - r
    /// 
    /// 在轴向坐标系统中，s 是隐式计算的，用于距离计算和立方体坐标转换。
    pub fn s(&self) -> i32 {
        -self.q - self.r
    }

    /// 计算两个六边形之间的距离（六边形格子数）
    /// 
    /// 使用立方体坐标距离公式：distance = (|q1-q2| + |r1-r2| + |s1-s2|) / 2
    /// 由于 s = -q - r，可以简化为当前实现。
    pub fn distance(&self, other: &Self) -> i32 {
        ((self.q - other.q).abs()
            + (self.q + self.r - other.q - other.r).abs()
            + (self.r - other.r).abs())
            / 2
    }

    /// 获取当前坐标的6个相邻六边形坐标
    /// 
    /// 返回顺序：右、右上、左上、左、左下、右下（顺时针方向）
    pub fn neighbors(&self) -> [HexCoord; 6] {
        [
            HexCoord::new(self.q + 1, self.r),       // 右
            HexCoord::new(self.q + 1, self.r - 1),   // 右上
            HexCoord::new(self.q, self.r - 1),       // 左上
            HexCoord::new(self.q - 1, self.r),       // 左
            HexCoord::new(self.q - 1, self.r + 1),   // 左下
            HexCoord::new(self.q, self.r + 1),       // 右下
        ]
    }

    /// 将六边形坐标转换为像素坐标（平面直角坐标系）
    /// 
    /// 使用轴向坐标到像素的转换公式：
    /// - x = size * (3/2 * q)
    /// - y = size * (sqrt(3)/2 * q + sqrt(3) * r)
    /// 
    /// 参数：
    /// - size: 六边形的大小（顶点到中心的距离）
    pub fn to_pixel(&self, size: f32) -> (f32, f32) {
        let x = size * (3.0 / 2.0 * self.q as f32);
        let y = size * (3.0f32.sqrt() / 2.0 * self.q as f32 + 3.0f32.sqrt() * self.r as f32);
        (x, y)
    }

    /// 将像素坐标转换为六边形坐标（核心算法）
    /// 
    /// **关键算法**：使用立方体坐标四舍五入确保点击检测准确性
    /// 
    /// 转换步骤：
    /// 1. 将像素坐标转换为浮点轴向坐标 (q, r)
    /// 2. 计算第三个立方体坐标 s = -q - r
    /// 3. 分别对三个坐标取整得到 (rq, rr, rs)
    /// 4. 检查取整误差，修正误差最大的坐标以保持 q + r + s = 0
    /// 
    /// 参数：
    /// - x, y: 像素坐标
    /// - size: 六边形的大小
    pub fn from_pixel(x: f32, y: f32, size: f32) -> Self {
        let q = (2.0 / 3.0 * x) / size;
        let r = (-1.0 / 3.0 * x + 3.0f32.sqrt() / 3.0 * y) / size;
        let s = -q - r;

        let mut rq = q.round();
        let mut rr = r.round();
        let mut rs = s.round();

        let q_diff = (rq - q).abs();
        let r_diff = (rr - r).abs();
        let s_diff = (rs - s).abs();

        if q_diff > r_diff && q_diff > s_diff {
            rq = -rr - rs;
        } else if r_diff > s_diff {
            rr = -rq - rs;
        } else {
            rs = -rq - rr;
        }

        Self::new(rq as i32, rr as i32)
    }

    /// 检查坐标是否在指定半径的地图范围内
    /// 
    /// 以原点 (0, 0) 为中心，检查当前坐标到中心的距离是否 <= radius
    pub fn is_valid(&self, radius: i32) -> bool {
        self.distance(&HexCoord::new(0, 0)) <= radius
    }

    /// 获取以指定中心为圆心、指定半径范围内的所有六边形坐标
    /// 
    /// 使用轴向坐标范围遍历：
    /// - q 从 -radius 到 radius
    /// - r 的范围取决于 q，确保 r 在有效的六边形范围内
    pub fn hex_range(center: &HexCoord, radius: i32) -> Vec<HexCoord> {
        let mut result = Vec::new();
        for q in -radius..=radius {
            let r1 = std::cmp::max(-radius, -q - radius);
            let r2 = std::cmp::min(radius, -q + radius);
            for r in r1..=r2 {
                result.push(HexCoord::new(center.q + q, center.r + r));
            }
        }
        result
    }

    /// 获取以原点 (0, 0) 为中心、指定半径范围内的所有六边形坐标
    /// 
    /// 调用 `hex_range` 方法，中心为原点。
    pub fn all_hexes(radius: i32) -> Vec<HexCoord> {
        Self::hex_range(&HexCoord::new(0, 0), radius)
    }
}

/// 六边形网格管理器
/// 
/// 封装六边形网格的核心参数和坐标转换逻辑，提供统一的网格操作接口。
/// 预计算所有有效的六边形坐标，避免重复计算。
#[derive(Clone)]
pub struct HexGrid {
    /// 地图半径（从中心到边缘的最大距离）
    radius: i32,
    /// 六边形大小（顶点到中心的距离，用于像素坐标转换）
    hex_size: f32,
    /// 所有有效的六边形坐标缓存（初始化时预计算）
    hexes: Vec<HexCoord>,
}

impl HexGrid {
    /// 创建新的六边形网格
    /// 
    /// 参数：
    /// - radius: 地图半径，决定地图中六边形格子的总数
    /// - hex_size: 六边形大小，用于坐标转换
    /// 
    /// **注意**：地图半径一旦确定，不应随意修改。根据项目规则，禁止擅自修改地图半径。
    pub fn new(radius: i32, hex_size: f32) -> Self {
        let hexes = HexCoord::all_hexes(radius);
        Self {
            radius,
            hex_size,
            hexes,
        }
    }

    /// 获取地图半径
    pub fn radius(&self) -> i32 {
        self.radius
    }

    /// 获取六边形大小
    pub fn hex_size(&self) -> f32 {
        self.hex_size
    }

    /// 获取所有有效的六边形坐标
    /// 
    /// 返回预计算的坐标列表，避免重复计算。
    pub fn hexes(&self) -> &[HexCoord] {
        &self.hexes
    }

    /// 将六边形坐标转换为像素坐标
    /// 
    /// 调用 HexCoord::to_pixel 方法，使用网格的 hex_size 参数。
    pub fn to_pixel(&self, coord: &HexCoord) -> (f32, f32) {
        coord.to_pixel(self.hex_size)
    }

    /// 将像素坐标转换为六边形坐标（带范围检查）
    /// 
    /// 与 HexCoord::from_pixel 不同，此方法会检查转换后的坐标是否在地图范围内。
    /// 如果坐标超出地图边界，返回 None。
    pub fn from_pixel(&self, x: f32, y: f32) -> Option<HexCoord> {
        let coord = HexCoord::from_pixel(x, y, self.hex_size);
        if coord.is_valid(self.radius) {
            Some(coord)
        } else {
            None
        }
    }

    /// 获取指定坐标的有效邻居（在地图范围内）
    /// 
    /// 调用 HexCoord::neighbors 获取所有邻居，然后过滤掉超出地图范围的坐标。
    pub fn get_neighbors(&self, coord: &HexCoord) -> Vec<HexCoord> {
        coord
            .neighbors()
            .into_iter()
            .filter(|c| c.is_valid(self.radius))
            .collect()
    }
}

/// 获取六边形集合的边界坐标
/// 
/// 边界定义：至少有一个邻居不在集合中的六边形。
/// 
/// 应用场景：城池扩展时寻找可扩展的边界地块。
pub fn get_boundary_hexes(hexes: &HashSet<HexCoord>) -> Vec<HexCoord> {
    let mut boundary = Vec::new();
    for hex in hexes {
        for neighbor in hex.neighbors() {
            if !hexes.contains(&neighbor) {
                boundary.push(*hex);
                break;
            }
        }
    }
    boundary
}
