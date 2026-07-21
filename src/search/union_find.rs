//! # 并查集数据结构
//!
//! 实现基于哈希表的并查集（Union-Find）数据结构，用于高效管理连通性查询。
//!
//! ## 算法特性
//! - 路径压缩（Path Compression）：在 find 操作中压缩路径，加速后续查询
//! - 按秩合并（Union by Rank）：根据树的深度合并，保持树的平衡
//! - 平均时间复杂度：近乎 O(1)（接近常数时间）
//!
//! ## 应用场景
//! - 搜索算法中的连通性判断
//! - 图的连通分量查询
//! - Kruskal 最小生成树算法

use std::collections::HashMap;

/// 并查集数据结构（通用类型）
/// 
/// 使用 HashMap 存储父节点和秩，支持动态添加元素。
/// 
/// 类型约束：
/// - T: Eq + Hash + Clone（用于 HashMap 的 key）
#[derive(Clone, Debug)]
pub struct UnionFind<T: Eq + std::hash::Hash + Clone> {
    /// 父节点映射（元素 -> 其父节点）
    parent: HashMap<T, T>,
    /// 秩映射（元素 -> 树的深度），用于按秩合并
    rank: HashMap<T, usize>,
}

impl<T: Eq + std::hash::Hash + Clone> UnionFind<T> {
    /// 创建新的并查集实例
    pub fn new() -> Self {
        Self {
            parent: HashMap::new(),
            rank: HashMap::new(),
        }
    }

    /// 插入新元素（初始时自身为根节点）
    /// 
    /// 如果元素已存在，则不执行任何操作。
    pub fn insert(&mut self, item: T) {
        if !self.parent.contains_key(&item) {
            self.parent.insert(item.clone(), item.clone());
            self.rank.insert(item, 0);
        }
    }

    /// 查找元素的根节点（带路径压缩）
    /// 
    /// **路径压缩**：在查找过程中，将路径上的所有节点直接连接到根节点，
    /// 加速后续查询。
    /// 
    /// 返回值：Some(root) 表示找到根节点，None 表示元素不存在。
    pub fn find(&mut self, item: &T) -> Option<T> {
        if !self.parent.contains_key(item) {
            return None;
        }

        let parent = self.parent.get(item).cloned().unwrap();
        if parent != *item {
            // 递归查找根节点并压缩路径
            let root = self.find(&parent).unwrap();
            self.parent.insert(item.clone(), root.clone());
            Some(root)
        } else {
            Some(parent)
        }
    }

    /// 合并两个元素所在的集合（按秩合并）
    /// 
    /// **按秩合并**：将秩较小的树合并到秩较大的树中，保持树的平衡。
    /// 如果两棵树的秩相同，合并后秩加1。
    /// 
    /// 返回值：true 表示合并成功，false 表示元素不存在或已在同一集合中。
    pub fn union(&mut self, a: &T, b: &T) -> bool {
        let root_a = self.find(a);
        let root_b = self.find(b);

        if root_a.is_none() || root_b.is_none() {
            return false;
        }

        let root_a = root_a.unwrap();
        let root_b = root_b.unwrap();

        // 已在同一集合中
        if root_a == root_b {
            return false;
        }

        let rank_a = self.rank.get(&root_a).copied().unwrap_or(0);
        let rank_b = self.rank.get(&root_b).copied().unwrap_or(0);

        // 按秩合并
        if rank_a < rank_b {
            self.parent.insert(root_a, root_b);
        } else {
            self.parent.insert(root_b, root_a.clone());
            if rank_a == rank_b {
                *self.rank.get_mut(&root_a).unwrap() += 1;
            }
        }

        true
    }

    /// 判断两个元素是否连通（在同一集合中）
    /// 
    /// 返回值：true 表示连通，false 表示不连通或元素不存在。
    pub fn connected(&mut self, a: &T, b: &T) -> bool {
        let root_a = self.find(a);
        let root_b = self.find(b);
        root_a.is_some() && root_b.is_some() && root_a == root_b
    }
}
