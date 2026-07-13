//! # 搜索系统模块
//!
//! 实现搜索算法的执行和状态管理系统。

use bevy::prelude::*;
use bevy::sprite_render::ColorMaterial;

use crate::render::hex_mesh::HexEntity;
use crate::render::systems::{update_map_render, update_search_render};
use crate::search::interface::SearchResource;
use crate::ui::systems::UiState;

pub fn handle_search_step(
    mut reader: MessageReader<crate::game::events::SearchStepEvent>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut search_resource: ResMut<SearchResource>,
    mut ui_state: ResMut<UiState>,
    map_resource: Res<crate::map::data::GameMapResource>,
    city_manager_resource: Res<crate::city::manager::CityManagerResource>,
    query: Query<(
        &HexEntity,
        &bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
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
                &query,
                &mut materials,
                &vis_state,
                &map_resource.map,
                &city_manager_resource.manager,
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
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut search_resource: ResMut<SearchResource>,
    mut ui_state: ResMut<UiState>,
    map_resource: Res<crate::map::data::GameMapResource>,
    city_manager_resource: Res<crate::city::manager::CityManagerResource>,
    query: Query<(
        &HexEntity,
        &bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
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
                    &query,
                    &mut materials,
                    &vis_state,
                    &map_resource.map,
                    &city_manager_resource.manager,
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
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut search_resource: ResMut<SearchResource>,
    mut ui_state: ResMut<UiState>,
    map_resource: Res<crate::map::data::GameMapResource>,
    city_manager_resource: Res<crate::city::manager::CityManagerResource>,
    query: Query<(
        &HexEntity,
        &bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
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
            &query,
            &mut materials,
            &map_resource.map,
            &city_manager_resource.manager,
        );
    }
}
