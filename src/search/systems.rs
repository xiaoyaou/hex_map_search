//! # 搜索系统模块
//!
//! 实现搜索算法的执行和状态管理系统。

use bevy::prelude::*;

use crate::city::manager::City;
use crate::game::state::AppState;
use crate::map::data::GameMapResource;
use crate::render::hex_mesh::HexEntity;
use crate::render::materials::SharedMaterials;
use crate::render::systems::{update_map_render, update_search_render};
use crate::search::interface::{
    SearchAlgorithmConfig, SearchResource, create_search_algorithm, get_algorithm_name,
};
use crate::ui::systems::UiState;

/// 搜索算法初始化系统
///
/// 在搜索模式下，自动检测起始/目标城池选择和算法变更，
/// 在条件满足时自动创建或重建搜索算法实例。
///
/// **触发条件**：
/// - 当前处于搜索模式
/// - 起始城池和目标城池均已选择
/// - 搜索算法尚未创建，或当前算法名称与 UI 选择的算法不一致
pub fn handle_search_init(
    ui_state: Res<UiState>,
    app_state: Res<AppState>,
    map_resource: Res<GameMapResource>,
    city_manager_resource: Res<crate::city::manager::CityManagerResource>,
    mut search_resource: ResMut<SearchResource>,
) {
    if !app_state.is_search_mode() {
        return;
    }

    let start_id = match ui_state.search_start_city_id {
        Some(id) => id,
        None => {
            search_resource.search = None;
            return;
        }
    };
    let target_id = match ui_state.search_target_city_id {
        Some(id) => id,
        None => {
            search_resource.search = None;
            return;
        }
    };

    // 检查是否需要初始化/重建
    let needs_init = match &search_resource.search {
        None => true,
        Some(existing) => existing.name() != get_algorithm_name(ui_state.selected_algorithm),
    };

    if needs_init {
        let cities: Vec<City> = city_manager_resource
            .manager
            .cities()
            .values()
            .cloned()
            .collect();

        let config = SearchAlgorithmConfig {
            map: map_resource.map.clone(),
            cities,
            start_city_id: start_id,
            target_city_id: target_id,
        };

        if let Some(search) = create_search_algorithm(ui_state.selected_algorithm, config) {
            info!(
                "搜索初始化: 算法={}, 起始={}, 目标={}",
                get_algorithm_name(ui_state.selected_algorithm),
                start_id,
                target_id
            );
            search_resource.search = Some(search);
        }
    }
}

pub fn handle_search_step(
    mut reader: MessageReader<crate::game::events::SearchStepEvent>,
    mut search_resource: ResMut<SearchResource>,
    mut ui_state: ResMut<UiState>,
    map_resource: Res<crate::map::data::GameMapResource>,
    city_manager_resource: Res<crate::city::manager::CityManagerResource>,
    mut query: Query<(
        &HexEntity,
        &mut bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    shared_materials: Res<SharedMaterials>,
) {
    for _ in reader.read() {
        if let Some(search) = &mut search_resource.search
            && let Some(_step) = search.step()
        {
            let vis_state = search.visualization_state();
            info!(
                "搜索步骤: 总成本={}, 扩展数={}",
                vis_state.total_cost,
                vis_state.expansions.len()
            );
            update_search_render(
                &mut query,
                &vis_state,
                &map_resource.map,
                &city_manager_resource.manager,
                &shared_materials,
            );
            ui_state.search_cost = vis_state.total_cost;

            if search.is_complete() {
                let success = search.is_success();
                info!(
                    "搜索完成: 成功={}, 总成本={}",
                    success, vis_state.total_cost
                );
                ui_state.show_search_result = true;
                ui_state.search_success = success;
                search_resource.auto_search = false;
            }
        }
    }
}

pub fn handle_search_auto(
    time: Res<Time>,
    mut search_resource: ResMut<SearchResource>,
    mut ui_state: ResMut<UiState>,
    map_resource: Res<crate::map::data::GameMapResource>,
    city_manager_resource: Res<crate::city::manager::CityManagerResource>,
    mut query: Query<(
        &HexEntity,
        &mut bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    shared_materials: Res<SharedMaterials>,
) {
    if !search_resource.auto_search {
        return;
    }

    search_resource.last_step_time += time.delta_secs();
    let step_interval = 0.5 / ui_state.search_speed;

    if search_resource.last_step_time >= step_interval {
        search_resource.last_step_time = 0.0;

        if let Some(search) = &mut search_resource.search {
            if let Some(_step) = search.step() {
                let vis_state = search.visualization_state();
                update_search_render(
                    &mut query,
                    &vis_state,
                    &map_resource.map,
                    &city_manager_resource.manager,
                    &shared_materials,
                );

                if search.is_complete() {
                    ui_state.show_search_result = true;
                    ui_state.search_success = search.is_success();
                    ui_state.search_cost = vis_state.total_cost;
                    search_resource.auto_search = false;
                }
            } else {
                search_resource.auto_search = false;
            }
        } else {
            search_resource.auto_search = false;
        }
    }
}

pub fn handle_search_reset(
    mut reader: MessageReader<crate::game::events::SearchResetEvent>,
    mut search_resource: ResMut<SearchResource>,
    mut ui_state: ResMut<UiState>,
    map_resource: Res<crate::map::data::GameMapResource>,
    city_manager_resource: Res<crate::city::manager::CityManagerResource>,
    mut query: Query<(
        &HexEntity,
        &mut bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    shared_materials: Res<SharedMaterials>,
) {
    for _ in reader.read() {
        info!("重置搜索");
        search_resource.auto_search = false;
        if let Some(search) = &mut search_resource.search {
            search.reset();
        }
        ui_state.show_search_result = false;
        ui_state.search_cost = 0;
        ui_state.search_success = false;

        update_map_render(
            &mut query,
            &map_resource.map,
            &city_manager_resource.manager,
            &shared_materials,
        );
    }
}
