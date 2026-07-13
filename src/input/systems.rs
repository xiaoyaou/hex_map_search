//! # 输入系统模块
//!
//! 实现鼠标点击处理和相机控制功能。

use bevy::input::ButtonInput;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;

use crate::city::manager::{CityManagerResource, CityOwner};
use crate::game::events::HexClickEvent;
use crate::game::state::AppState;
use crate::map::data::GameMapResource;
use crate::ui::systems::UiState;

pub fn mouse_click_to_hex(
    mut writer: MessageWriter<HexClickEvent>,
    input: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    camera: Query<(&Camera, &GlobalTransform)>,
    map_resource: Res<GameMapResource>,
    city_manager_resource: Res<CityManagerResource>,
    mut egui_contexts: bevy_egui::EguiContexts,
    app_state: Res<AppState>,
    mut ui_state: ResMut<UiState>,
) {
    if !input.just_pressed(MouseButton::Left) {
        return;
    }

    if let Ok(ctx) = egui_contexts.ctx_mut()
        && ctx.is_pointer_over_egui()
    {
        return;
    }

    let window = match windows.single() {
        Ok(w) => w,
        Err(_) => return,
    };
    let (camera, camera_transform) = match camera.single() {
        Ok(c) => c,
        Err(_) => return,
    };

    if let Some(cursor_position) = window.cursor_position()
        && let Ok(ray) = camera.viewport_to_world(camera_transform, cursor_position)
    {
        let world_position = ray.origin.truncate();
        let coord = map_resource
            .grid
            .from_pixel(world_position.x, world_position.y);
        if let Some(coord) = coord {
            let is_city = city_manager_resource.manager.get_city_at(&coord).is_some()
                || city_manager_resource
                    .manager
                    .get_city_at_area(&coord)
                    .is_some();
            writer.write(HexClickEvent { coord, is_city });

            if app_state.is_search_mode()
                && let Some(city) = city_manager_resource.manager.get_city_at(&coord)
            {
                if city.owner == CityOwner::Player {
                    ui_state.search_start_city_id = Some(city.id);
                    info!("搜索模式：选择起始城池 ID={}", city.id);
                } else {
                    ui_state.search_target_city_id = Some(city.id);
                    info!("搜索模式：选择目标城池 ID={}", city.id);
                }
            }
        }
    }
}

pub fn camera_control(
    mut query: Query<&mut Transform, With<Camera>>,
    input: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    mut last_mouse_pos: Local<Option<Vec2>>,
    mut scroll_events: MessageReader<MouseWheel>,
    mut egui_contexts: bevy_egui::EguiContexts,
) {
    let mut transform = match query.single_mut() {
        Ok(t) => t,
        Err(_) => return,
    };
    let window = match windows.single() {
        Ok(w) => w,
        Err(_) => return,
    };

    if let Ok(ctx) = egui_contexts.ctx_mut()
        && ctx.is_pointer_over_egui()
    {
        return;
    }

    if input.pressed(MouseButton::Right) {
        if let Some(cursor_pos) = window.cursor_position() {
            if let Some(last_pos) = last_mouse_pos.as_ref() {
                let delta = cursor_pos - *last_pos;
                transform.translation.x -= delta.x * transform.scale.x;
                transform.translation.y += delta.y * transform.scale.y;
            }
            *last_mouse_pos = Some(cursor_pos);
        }
    } else {
        *last_mouse_pos = None;
    }

    for scroll_event in scroll_events.read() {
        let zoom = 1.0 + scroll_event.y * 0.1;
        let current_scale = transform.scale.x;
        let new_scale = (current_scale * zoom).clamp(0.1, 5.0);
        info!("缩放: {} -> {}", current_scale, new_scale);
        transform.scale = Vec3::splat(new_scale);
    }
}
