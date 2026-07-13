//! # UI 系统模块
//!
//! 实现游戏界面的 UI 渲染和交互逻辑，包括控制面板、模式切换和搜索参数配置。

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::city::manager::{CityManagerResource, CityOwner};
use crate::game::events::{
    DeleteCityEvent, LoadMapEvent, SaveMapEvent, SearchResetEvent, SearchStepEvent, SwitchModeEvent,
};
use crate::game::state::AppState;
use crate::search::interface::AlgorithmType;
use crate::search::interface::{
    SearchResource, get_algorithm_description, get_algorithm_name, get_all_algorithm_types,
};

/// 绘制模式枚举 - 定义用户在地图上可以执行的编辑操作
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawMode {
    /// 添加玩家城池
    #[default]
    AddPlayerCity,
    /// 添加敌方城池
    AddEnemyCity,
    /// 添加山脉（障碍物）
    AddMountain,
    /// 扩展选中城池的区域
    ExpandCityArea,
    /// 重置地块为空白
    ResetCell,
}

/// UI 状态资源 - 存储用户界面相关状态
#[derive(Resource, Default, Clone)]
pub struct UiState {
    /// 当前绘制模式
    pub draw_mode: DrawMode,
    /// 当前选中的城池 ID
    pub selected_city_id: Option<u32>,
    /// 当前选择的搜索算法类型
    pub selected_algorithm: AlgorithmType,
    /// 搜索速度倍率 (0.1x - 2.0x)
    pub search_speed: f32,
    /// 是否显示搜索结果
    pub show_search_result: bool,
    /// 搜索总成本
    pub search_cost: u32,
    /// 搜索是否成功
    pub search_success: bool,
    /// 搜索起始城池 ID（玩家城池）
    pub search_start_city_id: Option<u32>,
    /// 搜索目标城池 ID（敌方城池）
    pub search_target_city_id: Option<u32>,
}

pub fn draw_ui(
    mut egui_contexts: EguiContexts,
    mut ui_state: ResMut<UiState>,
    app_state: Res<AppState>,
    city_manager_resource: Res<CityManagerResource>,
    mut search_resource: ResMut<SearchResource>,
    mut delete_writer: MessageWriter<DeleteCityEvent>,
    mut switch_writer: MessageWriter<SwitchModeEvent>,
    mut save_writer: MessageWriter<SaveMapEvent>,
    mut load_writer: MessageWriter<LoadMapEvent>,
    mut step_writer: MessageWriter<SearchStepEvent>,
    mut reset_writer: MessageWriter<SearchResetEvent>,
    mut fonts_initialized: Local<bool>,
) {
    let ctx = match egui_contexts.ctx_mut() {
        Ok(ctx) => ctx,
        Err(_) => return,
    };

    // 加载 CJK 字体（Microsoft YaHei）
    if !*fonts_initialized {
        let mut fonts = egui::FontDefinitions::default();

        // 尝试加载 Windows 系统中的 Microsoft YaHei 字体
        if let Ok(font_bytes) = std::fs::read("C:\\Windows\\Fonts\\msyh.ttc") {
            fonts.font_data.insert(
                "msyh".to_string(),
                egui::FontData::from_owned(font_bytes).into(),
            );
            fonts
                .families
                .get_mut(&egui::FontFamily::Proportional)
                .unwrap()
                .insert(0, "msyh".to_string());
            fonts
                .families
                .get_mut(&egui::FontFamily::Monospace)
                .unwrap()
                .insert(0, "msyh".to_string());

            ctx.set_fonts(fonts);
            info!("CJK font loaded successfully");
        } else {
            warn!("Failed to load CJK font, falling back to default");
        }

        *fonts_initialized = true;
    }

    egui::Window::new("Control Panel")
        .fixed_pos(egui::pos2(10.0, 10.0))
        .fixed_size(egui::vec2(250.0, 450.0))
        .show(ctx, |ui| {
            ui.label("=== Mode ===");

            if app_state.is_drawing_mode() {
                ui.radio_value(
                    &mut ui_state.draw_mode,
                    DrawMode::AddPlayerCity,
                    "Add Player City",
                );
                ui.radio_value(
                    &mut ui_state.draw_mode,
                    DrawMode::AddEnemyCity,
                    "Add Enemy City",
                );
                ui.radio_value(
                    &mut ui_state.draw_mode,
                    DrawMode::AddMountain,
                    "Add Mountain",
                );
                ui.radio_value(
                    &mut ui_state.draw_mode,
                    DrawMode::ExpandCityArea,
                    "Expand City Area",
                );
                ui.radio_value(&mut ui_state.draw_mode, DrawMode::ResetCell, "Reset Cell");

                ui.separator();

                ui.label("=== City Info ===");
                if let Some(id) = ui_state.selected_city_id
                    && let Some(city) = city_manager_resource.manager.get_city(id)
                {
                    ui.label(format!("City ID: {}", city.id));
                    ui.label(format!(
                        "Owner: {}",
                        if city.owner == CityOwner::Player {
                            "Player"
                        } else {
                            "Enemy"
                        }
                    ));
                    ui.label(format!("Size: {}", city.size()));
                    ui.label(format!("Expansion Cost: {}", city.expansion_cost()));

                    if ui.button("Delete City").clicked() {
                        delete_writer.write(DeleteCityEvent { city_id: id });
                        ui_state.selected_city_id = None;
                    }
                }

                ui.separator();

                if ui.button("Switch to Search Mode").clicked() {
                    switch_writer.write(SwitchModeEvent { to_search: true });
                }

                if ui.button("Save Map").clicked() {
                    save_writer.write(SaveMapEvent);
                }

                if ui.button("Load Map").clicked() {
                    load_writer.write(LoadMapEvent);
                }
            } else {
                ui.label("=== Search Mode ===");

                // 起始城池（点击地图上的玩家城池中心选择）
                ui.label("Start City (Click Player City):");
                if let Some(id) = ui_state.search_start_city_id {
                    ui.label(format!("Selected: City {}", id));
                } else {
                    ui.label("Not selected");
                }

                // 目标城池（点击地图上的敌方城池中心选择）
                ui.label("Target City (Click Enemy City):");
                if let Some(id) = ui_state.search_target_city_id {
                    ui.label(format!("Selected: City {}", id));
                } else {
                    ui.label("Not selected");
                }

                ui.separator();

                // 算法选择下拉框
                ui.label("Algorithm:");
                egui::ComboBox::from_id_salt("algorithm_selector")
                    .selected_text(get_algorithm_name(ui_state.selected_algorithm))
                    .show_ui(ui, |ui| {
                        for algo_type in get_all_algorithm_types() {
                            ui.selectable_value(
                                &mut ui_state.selected_algorithm,
                                algo_type,
                                get_algorithm_name(algo_type),
                            );
                        }
                    });

                // 算法描述
                ui.label(format!(
                    "Description: {}",
                    get_algorithm_description(ui_state.selected_algorithm)
                ));

                ui.separator();

                ui.label(format!("Search Speed: {:.1}x", ui_state.search_speed));
                ui.add(egui::Slider::new(&mut ui_state.search_speed, 0.1..=2.0));

                if ui.button("Step Search").clicked() {
                    step_writer.write(SearchStepEvent);
                }

                if ui.button("Auto Search").clicked() {
                    search_resource.auto_search = true;
                }

                if ui.button("Reset Search").clicked() {
                    reset_writer.write(SearchResetEvent);
                }

                if ui.button("Switch to Draw Mode").clicked() {
                    switch_writer.write(SwitchModeEvent { to_search: false });
                }

                ui.separator();

                if ui_state.show_search_result {
                    ui.label(format!(
                        "Search Result: {}",
                        if ui_state.search_success {
                            "Success"
                        } else {
                            "Failed"
                        }
                    ));
                    ui.label(format!("Total Cost: {}", ui_state.search_cost));
                }
            }
        });
}
