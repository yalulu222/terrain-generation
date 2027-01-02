# planet 모듈 의존 관계
파일 맨 위의 use 줄이 다른 파일에서 가져다 쓰는 것 전부다.

## color_maps
- core_defs: C, CLIM, Col, Rgb, cross, fd_cos, fd_sin, fw, hyp3, mix, norm
- crust_map: VO_OUT
- erosion_rivers: hp_coast_current, rb_n
- grid: IN, build, fbm3, mark, vn
- rain_names: hp_plates_ptr
- river_graph_finish: NB, RS_OUT, STORE, STORE_SCRATCH, TILE, TS_OUT, hp_erosion_stage, hp_erosion_stage_ptr, hp_relief_stage, hp_relief_stage_ptr, hp_river_stage, hp_river_stage_ptr, hp_store_set, hp_tile_labels, hp_tile_stage, hp_tile_stage_ptr, hp_vent_marks, nb_f64
## core_defs
- 없음
## crust_map
- core_defs: C, Mulberry, fd_cos, fd_exp, fd_sin, fw, hf, v8_hypot3
- grid: vn
- terrain_field: crust_stage1, fbm_split3, field, gs, norm3, tec, wp
## erosion_rivers
- core_defs: cross, fd_cos, fd_exp, fd_sin, rnd, sst, v8_hypot3
- grid: fbm3, vn
## fire_biome
- color_maps: WORLD_STORE, hp_lake_temp
- core_defs: CLIM, Col, fd_cos, fd_exp, fd_sin, hyp3
- grid: fbm3, vn
- rain_names: hp_biome
- river_graph_finish: RG_OUT, RG_SLOPE
## grid
- core_defs: Mulberry, RNG, cross, fd_cos, fd_sin, norm, rnd
## plates_driver
- color_maps: hp_fw_from_plates, hp_gen_relief_inputs, hp_ico, hp_plate_grid, hp_plate_grid_apply, hp_world_run
- core_defs: CLIM
- crust_map: hp_terrain_field_batch, hp_volcano_list
- fire_biome: hp_climate_cells, hp_climate_inputs
- grid: F, V
- rain_names: hp_plates, hp_plates_ptr
- river_graph_finish: hp_climate_store
- terrain_field: hp_fw_nplate
- water_flow: hp_c_ptr
## rain_names
- core_defs: Grid, Mulberry, grid, hp_climate_geometry, hp_wind_rotate, norm, rnd
- crust_map: hp_crust_map
- erosion_rivers: hp_moist_prep, hp_wind_smooth
- fire_biome: hp_ebm_solve
- grid: BUF, fbm3, hp_climate_vapor, hp_face_noise, hp_wind_static_batch, ib, land_comps, merge_leaves, pick, roughen, sea_basins, shape
- terrain_field: hp_tec_many
- water_flow: hp_flow_vector_project, hp_stress_kernel
## river_graph_finish
- core_defs: CLIM, Col, RNG, Rgb, fw, grid, hp_climate_geometry, hp_wind_rotate, hyp3, mix
- crust_map: hp_terrain_field_batch, hp_terrain_volcano_batch
- erosion_rivers: hp_anabranch, hp_calm, hp_chains, hp_coast_current, hp_dampness, hp_delta, hp_drain_ends, hp_hydro_lakes, hp_interior_relief, hp_moist_prep, hp_old_belts, hp_pit_fill, hp_rift_islands, hp_river_basins, hp_river_cleanup, hp_river_tiles, hp_settle, hp_shape_land, hp_tile_finish
- fire_biome: hp_carve, hp_climate_cells, hp_ebm_solve, hp_fu_runoff, hp_space_rivers
- grid: fbm3, hp_climate_firstpass, hp_wind_static_batch, vn
- rain_names: hp_climate_final, hp_climate_init, hp_land_rank, hp_rain_field, hp_sample_map, hp_uplift, hp_vol_grid, hp_vol_grid_ptr, ocean_solve, wind_apply
- terrain_field: hp_tec_many
- water_flow: hp_c_ptr, hp_river_channel_select, hp_tree_kernel
## terrain_field
- core_defs: C, FieldWorld, Mulberry, b, fd_exp, fw, sst, take, v8_hypot3
- grid: vn
## water_flow
- core_defs: C, Consts

## relief (추가)

river_graph_finish 의 지형 기복 단계(hp_relief_stage, relief_key, mix_in)와 rain_names 의 hp_uplift 를 옮겼다. 위 목록의 해당 항목은 relief 를 본다. constant_names 는 terrain_field 의 C[] 번호 이름, constant_notes.json 은 M_JSON 내용이다.
