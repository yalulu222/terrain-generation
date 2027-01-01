# WASM 의존성 인벤토리 (2번 단계, 코드 수정 없음)

## 조사 방법과 한계
- 정적: 4개 모듈의 export 이름(render 18, tile 1, planet 132, extra 8)을 JS 에서 이름으로 대조. `pos` 같은 짧은 이름은 오탐 가능.
- 동적: Node 헤드리스, 기본 설정, 생성 1회 + 최대 200프레임. 클릭·화면 전환은 실행하지 않음(아래 분류는 코드 읽기 기준).

## 실측 (타일 92,162, 삼각형 552,960)
- 생성+200프레임의 export 호출 55,674회, 80종. 그중 hp_climate_select/ptr 가 각 26,794회: buildNow → bioMap → clmRow (타일 단위 동기 조회).
- 지형 메시(p,c,n,i) 24.1MB. 타일 묶음 약 7.4MB(계산값). 기후 저장소 48 f64/타일 = 약 35MB(계산값).

## 발견한 버그 (3-1 에서 수정함. 아래는 수정 전 측정)
render.js `__rsDraw` 의 `var n=d.t.length` 가 메시 캐시 변수 `n` 을 가려, 매 프레임 지형 메시 전체를 다시 업로드한다.
임시 사본에서 이름만 바꾸면 rs_upload 가 199회 → 1회 (Node 스텁 환경. 브라우저 확인 필요).

## 호출 분류
| 유형 | 대상 | 빈도 | Worker 이후 |
|---|---|---|---|
| 생성 | hp_grid_prep, hp_world_plates, hp_run_terrain, hp_rg_split, hp_tile_pack, hp_mesh_buffers, bioMap 계열 | 생성당 | Worker 안에서 실행 |
| 프레임 렌더 | rs_* | 프레임당 | 메인 유지(render 모듈) |
| 포인터 | rs_ray, hp_pick_set/walk, ray_fan, sel_fan, pick | 클릭당 | 메인 유지(스냅샷 필요) |
| 타일 정보창 | hp_river_at, hp_tile_season, hp_climate_select/ptr, hp_lake_fill, hp_glac_lat | 클릭당 | 비동기 getTileInfo 하나로 |
| 화면 전환 | hp_vert_colors, paint*, hp_ramp, hp_rain_field, hp_flow_tex, hp_terrain_color 등 | 전환당 | Worker 요청, 색 버퍼 반환 |

## Worker 이전을 막는 동기 의존성
1. planet 메모리를 나중에 읽는 getter: World 열(hp_world_col), 타일 저장소(hp_store_ptr), 기후 저장소(hp_climate_ptr).
2. 조회 함수가 planet 의 static 상태를 읽음. 메인에 두 번째 인스턴스를 만들어도 상태가 비어 있어 쓸 수 없음.
3. 선택·지도·범례 코드가 `T` 를 동기로 읽음.

## 데이터 규격 (제안)
원칙: planet 인스턴스는 Worker 에만 둔다. 메인은 아래 스냅샷(Transferable)과 render/extra 모듈만 쓴다.

- `generate(config, jobId)` → `progress{jobId,phase}` / `done{jobId,snapshot}` / `error{jobId,phase,message}`
- snapshot: `mesh`(hp_mesh_buffers 13개 + color u8 + 텍스처 가중치), `tiles`(hp_tile_pack 덩어리 + 표), `graph`(이웃 offset/adj u32), `riverStems`, `plates`, `scalars`(sea, 임계값, T0)
- `getTileInfo(jobId,i)` → {강, 기후, 계절, 바이옴} (35MB 기후 저장소는 보내지 않음)
- `getLayer(jobId,view)` → {color u8, legend 통계}
- 취소: 동기 WASM 은 중간에 멈출 수 없으므로 Worker 를 terminate 하고 새로 만든다(캐시는 사라짐).
- jobId 가 현재와 다른 응답은 버린다.

## 전수 목록 (파일 · 함수 · memory.buffer 접근 수 · export)
| 파일 | 함수 | mem | export |
|---|---|---|---|
| app/02-mesh-color.js | fbm | 0 | hp_fbm |
| app/02-mesh-color.js | ico2 | 2 | faces flen hp_ico verts vlen |
| app/02-mesh-color.js | rampRun | 0 | hp_ramp |
| app/02-mesh-color.js | vn | 0 | hp_vn |
| app/03-view-layers.js | glacCol | 1 | hp_glac_col |
| app/03-view-layers.js | glacSea | 0 | hp_glac_lat |
| app/03-view-layers.js | holdClimate | 0 | hp_climate_held hp_climate_store |
| app/03-view-layers.js | lakeTemp | 0 | hp_climate_select hp_lake_fill |
| app/03-view-layers.js | rainField | 0 | hp_rain_field hp_store_ptr |
| app/03-view-layers.js | terrainColors | 0 | hp_terrain_color |
| app/04-biome-climate.js | bioDetail | 0 | hp_tile_season |
| app/04-biome-climate.js | bioMap | 0 | hp_bio_stored hp_biome hp_coast_run |
| app/04-biome-climate.js | biomeOf | 0 | hp_biome_rule |
| app/04-biome-climate.js | climateRust | 1 | hp_climate_cells hp_climate_compute hp_climate_ptr hp_climate_select hp_free_f64 hp_store_len hp_store_ptr |
| app/04-biome-climate.js | clmRow | 1 | hp_climate_ptr hp_climate_select |
| app/04-biome-climate.js | eco | 0 | hp_eco |
| app/04-biome-climate.js | fireSim | 0 | hp_climate_select hp_fire_run |
| app/04-biome-climate.js | flowColorRun | 0 | hp_flow_color |
| app/04-biome-climate.js | lakeSim | 0 | hp_lake_season |
| app/04-biome-climate.js | report | 0 | hp_report |
| app/04-biome-climate.js | tileStore | 1 | hp_alloc_f64 hp_free_f64 hp_store_len hp_store_set |
| app/05-regions-tectonics.js | bioLegend | 0 | hp_bio_count |
| app/05-regions-tectonics.js | nameMaps | 1 | hp_maps hp_maps_ptr |
| app/05-regions-tectonics.js | refreshFieldLattice | 0 | hp_world_lattice |
| app/05-regions-tectonics.js | rfRun | 3 | hp_alloc_f64 hp_field_point hp_fw_set hp_tec_point |
| app/05-regions-tectonics.js | rfSync | 0 | hp_fw_from_plates hp_fw_nplate hp_plate_grid_apply |
| app/07-temperature.js | ebmSolve | 0 | hp_ebm_solve |
| app/07-temperature.js | rustF64 | 2 | hp_alloc_f64 hp_free_f64 |
| app/08-scene-rivers.js | hpRiverSurfBatch | 2 | hp_alloc_f32 hp_alloc_f64 hp_alloc_u32 hp_free_f32 hp_free_f64 hp_free_u32 hp_surf_eval |
| app/08-scene-rivers.js | hpRiverSurfCache | 1 | hp_alloc_f64 hp_alloc_u32 hp_free_f64 hp_free_u32 hp_surf_cache_free hp_surf_cache_new |
| app/08-scene-rivers.js | riverRibbonRust | 0 | hp_ribbon_build hp_ribbon_mesh |
| app/08-scene-rivers.js | riverTris | 0 | hp_river_arrows |
| app/09-gamedata-wind-channels.js | flowTex | 0 | hp_flow_tex |
| app/09-gamedata-wind-channels.js | riverLine | 0 | hp_river_at |
| app/09b-generate.js | buildNow | 3 | hp_grid_faces hp_grid_len hp_grid_prep hp_grid_ptr hp_grid_vf pos |
| app/09b-generate.js | fillColors | 0 | hp_vert_colors |
| app/09b-generate.js | meshBuffers | 4 | hp_alloc_f64 hp_alloc_u32 hp_alloc_u8 hp_free_f64 hp_free_u32 hp_free_u8 hp_mesh_buf hp_mesh_buffers hp_mesh_len |
| app/09b-generate.js | terrain | 11 | hp_rg_json hp_rg_split hp_river_stage_ptr hp_run_terrain hp_set_old_climate hp_store_len hp_store_ptr hp_tile_pack hp_tile_pack_ptr hp_tile_pack_table hp_world_col hp_world_kind hp_world_len tile_alloc |
| app/09b-generate.js | world | 1 | hp_plates_ptr hp_rng_swap hp_world_plates |
| app/10b-paint.js | rampView | 1 | ramp_stops |
| app/10b-paint.js | recolor | 3 | paint paint_in paint_rs |
| app/11-input-picking.js | eBuf | 1 | buf |
| app/11-input-picking.js | rayTile | 0 | ray_fan |
| app/11-input-picking.js | rayTile0 | 0 | hp_pick_set hp_pick_walk hp_store_len hp_store_ptr pick |
| app/11-input-picking.js | selMesh | 0 | sel_fan |
| app/12-flatmap.js | mapImage | 2 | hp_alloc_f64 hp_alloc_u8 hp_free_f64 hp_free_u8 hp_map_image |
| app/12-flatmap.js | paintSync | 0 | paint |
| app/12-flatmap.js | strokeMapRivers | 0 | hp_map_rivers |
| app/12-flatmap.js | thTable | 1 | th_table |
| render.js | AMref | 1 | rs_lalloc rs_lp rs_lseq rs_lup |
| render.js | __rsDraw | 4 | rs_alloc rs_c rs_cam rs_draw rs_i rs_in rs_lalloc rs_li rs_lp rs_lup rs_p rs_ralloc rs_rdraw rs_rpack rs_rup rs_upload |
| render.js | __rsRay | 1 | rs_ray |
| render.js | init | 8 |  |
| tile-store.js | __hpOwn | 1 | tile_alloc |
| wasm-bridge.js | __hpBasins | 0 | out_len sea_basins |
| wasm-bridge.js | __hpCornerGraph | 0 | corner_graph |
| wasm-bridge.js | __hpLand | 0 | land_comps out_len |
| wasm-bridge.js | __hpRing | 1 | out_pos pos smooth_ring |
| wasm-bridge.js | __hpSyncC | 3 | hp_c_len hp_c_ptr hp_m_len hp_m_ptr |
| wasm-bridge.js | __hpTileGraph | 0 | tile_graph |
| wasm-bridge.js | get | 1 | out_ints |
| wasm-bridge.js | put | 0 | ints |
| wasm-bridge.js | rings | 0 | ints |
| wasm-bridge.js | view | 1 |  |
