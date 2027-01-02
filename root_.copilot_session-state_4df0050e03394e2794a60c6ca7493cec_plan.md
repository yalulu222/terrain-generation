# PR #2 코드 근거 기반 아키텍처 조사·설계

## 기준과 조사 범위

- 기준: `copilot/rust-wasm-state-refactor-20270102`, PR #2 head `08bcbaf38d77eb7790562a715c426d194c1b5508` (`main` 기준).
- 이 문서는 저장소 코드와 해당 커밋의 함수·호출·메모리 접근을 근거로 정리했다. 저장소 문서는 방향·용어 확인에만 참고했다.
- 브라우저, 렌더링, 테스트, 빌드는 실행하지 않았다. 이 결과는 정적 조사이며 UI 동작과 포인터 수명 가정은 동적으로 검증되지 않았다.
- 조사 중 저장소 코드는 수정하지 않았다. 로컬 작업 브랜치는 `main`으로 복귀했고 작업 트리는 깨끗하다. 저장소 루트 `.patch` 없음.

## 1. JS 전역 읽기·쓰기와 파일 간 의존

### 로딩과 공유 범위

- `index.html`은 보통 `<script>`로 `config.js`, `diagnostics.js`, `wasm-data.js`, `render.js`, `tile-store.js`, `wasm-bridge.js`를 먼저 읽고, 본문 끝에서 `textures.js`, Three.js, `extra-wasm.js`, `app.js`, UI 스크립트를 읽는다.
- `js/app.js`는 `js/app/`의 17개 파일을 순서대로 동기 `XMLHttpRequest`로 읽어 한 문자열로 붙인 뒤 `<script>`에 넣는다. 조각은 각각 독립된 ES 모듈이 아니다. 첫 조각이 연 `initApp`/IIFE 범위 안에서 뒤 조각의 변수와 함수가 같은 lexical scope를 공유하므로 실제 의존 계약은 파일 순서와 이름 검색이다.
- `config.js`의 `__C`, `__C0`, `__M`, `CHG`, `DVS`, `DV`, `dvSet`은 별도 스크립트 전역이다. 설정·상수 배열은 `wasm-bridge.js`가 planet WASM에서 읽고 `__hpSyncC`로 다시 쓴다.

### 브라우저 `window` 공유 상태

- WASM·버퍼 브리지: `__HP_WASM_B64`, `__hpX`, `__hpRust`, `__hpRustReady`, `__hpRustStatus`, `__hpE`, `__hpTileMod`, `__hpSyncC`, `__hpRing`, `__hpOwn`, `__hpOwn3`, `__hpOwnLists`, `__hpPts`, `__hpRecords`.
- 렌더 경계: `__rsGeo`, `__rsL`, `__rsR`, `__rsA`, `__rsView`, `__rsDraw`, `__rsRay`, `__rsWake`, `__rsColorChanged`. `render.js`는 이들 중 씬 배열을 읽어 별도 render WASM 메모리로 복사하고 WebGL 업로드를 맡는다.
- 앱·진단·UI 공유: `__hpGen`, `__hpPhase`, `__hpStat`, `__hpRustMetrics`, `__hpDiag`, `__hpWebGL`, `__hpWebGL2`, `__hpLD`, `__hpThreeLoadAttempts`, `__hpRiverJ`, `__hpSurfTopology`, `__clmMade`, `__envSync`, `__f_bl`, `__f_dn`, `hpAIShot`, `__TXD`, `__HP_DISABLE_RIBBON_RUST`.
- 이 중 일부는 진단·표시 편의를 위한 값이고, 일부는 실제 데이터·렌더 흐름의 결합점이다. `window` 접근을 모듈화 시 한꺼번에 제거하기보다 WASM 브리지·렌더 API·진단/옵션 API로 나누어 소유자를 명시해야 한다.

### 앱 조각 간 주요 의존과 순환

- `01-boot.js`가 공유 화면 상태와 `initApp` 범위를 열고, 이후 조각은 `UI`, `globe`, `LAST`, `T`, 설정·DOM·WASM helper에 직접 접근한다.
- `03-view-layers.js`의 기온/습도/강수 처리에서 `clmRow` 등 `04-biome-climate.js` 함수를 쓰고, 04의 `climateRust`/바이옴 계산은 다시 03의 `rainField`/`humField`를 부른다. 두 영역은 양방향 의존이다.
- `09b-generate.js`는 앞쪽 지형·판·기후 계산기와 뒤쪽 `10-textures-plots.js` helper를 조합해 메시를 만들며, `generate()`는 뒤에서 정의되는 `planetService`를 호출한다. 순서 결합이 런타임 초기화 계약으로 남아 있다.
- `09d-planet-service.js`는 독립 서비스가 아니라 같은 클로저의 도메인 helper, `window.__hpRust`, `LAST`, `PC`, `BIO`, `LEGEND_STOPS` 등을 사용한다. 10b/11/12/13의 화면 코드는 서비스뿐 아니라 여러 전역 helper와 UI/Three 객체에도 직접 의존한다.
- `10b-paint.js`는 `LAST`와 renderer/extra WASM 상태를 직접 읽고, 11/12는 `PlanetService`와 UI/지도 상태를 섞어 쓴다. 앱 조각의 전체 의존 그래프는 별도 import/export가 없어 완전한 정적 그래프로 확인할 수 없다. 이는 코드상 한계이지 “의존 없음”을 뜻하지 않는다.

## 2. Rust 모듈 호출과 FFI/포인터 경계

### 모듈 결합

- `rust/planet.rs`는 `color_maps`, `core_defs`, `crust_map`, `erosion_rivers`, `fire_biome`, `grid`, `mesh_buffers`, `plates_driver`, `rain_names`, `relief`, `river_graph_finish`, `river_query`, `terrain_field`, `tile_pack`, `view_color`, `water_flow`를 같은 planet 모듈에 선언한다.
- `river_graph_finish.rs`는 침식·기후·강·판·지형 모듈을 모아 생성 단계를 조립하는 중심 모듈이다. `color_maps.rs`도 세계/지형 결과와 생성 단계에 폭넓게 접근한다.
- 확인 가능한 순환 의존 예: `color_maps` → `fire_biome::hp_rg_floodplain`, `fire_biome` → `color_maps::{WORLD_STORE,elevation_m,hp_lake_temp}`. 또 `color_maps` → `relief`/`river_graph_finish`, `relief` → `river_graph_finish`, `river_graph_finish` → `relief`/여러 생성 모듈로 연결된다.

### hp_*가 내부 구현 호출에 재사용됨

- `plates_driver::hp_world_plates` → `hp_ico` → `hp_generate_plates`; `hp_climate_compute`는 `hp_c_ptr`, `hp_climate_inputs`, `hp_climate_cells`, `hp_climate_store`를 직접 호출한다.
- `river_graph_finish`의 생성 경로는 `hp_erosion_stage`, `hp_carve`, `hp_river_basins`, `hp_climate_*`, `hp_land_rank`, `hp_rain_field`, `hp_tree_kernel` 등 여러 `hp_*` 함수를 연쇄 호출한다. 이들은 WASM ABI 이름이기도 하다.
- `mesh_buffers::hp_mesh_buffers`는 `hp_mesh_run`과 `hp_mesh_normals`를, `tile_pack::hp_tile_pack`은 `hp_floodplain_run`을, `river_query::hp_river_at`은 `hp_rg_col`을 내부에서 호출한다.
- 따라서 현재 `hp_*` 접두사/`extern "C"` 함수는 경계용 thin wrapper에 한정되지 않는다. ABI 함수명과 내부 계산 API가 겹쳐 ABI 변경·안전한 slice 기반 내부 API 분리가 어렵다.

### 포인터 기반 ABI

- JS가 포인터를 읽는 주요 예: `hp_world_col`, `hp_store_ptr`, `hp_climate_ptr`, `hp_river_stage_ptr`, `hp_rg_json`, `hp_grid_ptr`, `hp_plates_ptr`, `hp_mesh_buf`, `hp_tile_pack_ptr/table`, `hp_c_ptr`; renderer 쪽에는 `rs_p/c/i/in/ray`, `rs_lp/li`가 있다.
- `hp_world_col`은 `WORLD_STORE`의 `Col` 벡터를, `hp_climate_ptr`는 `CLIM` 벡터를, `hp_mesh_buf`는 `OUT`을, `hp_tile_pack_ptr/table`은 `PACK`을 가리킨다. `hp_store_ptr`는 슬롯에 따라 이웃 `NB` 또는 `STORE_SCRATCH`의 재사용 버퍼를 반환한다.
- 포인터는 소유 Vec/String의 재할당·clear/교체, scratch의 다음 사용, 인스턴스 메모리 성장 시 안정성을 보장하지 않는다. 현재 JS는 많은 결과를 즉시 `.slice()`/복사하지만, 기후 지연 getter와 tile-store 메모리 뷰는 예외적으로 WASM 소유 메모리를 나중에도 읽는다. 반환 포인터의 구체 수명 계약은 코드에 API 수준으로 명시돼 있지 않다.

## 3. 전역 상태 소유자와 WASM 메모리 수명

### JS 소유 상태

| 상태 | 현재 소유 위치 | 코드상 역할·수명 |
|---|---|---|
| `__C`, `__C0`, `__M`, `CHG`, `DVS`, `DV` | `config.js` 전역 | 상수/설정. `__hpSyncC`로 planet WASM의 `C` 메모리와 동기화 |
| `LAST`, `CT`, `CK`, `WC`, `SCR`, `UI`, `G` | `initApp`의 공유 클로저 | 현재 월드/캐시, 생성 설정, UI 상태. `LAST`는 단일 활성 월드를 가리키며 재생성 때 교체/해제 |
| `PlateStageCache`, `PLATES`, `PC`, `GCH`, `BASE_TOPO_CACHE`, `WORLD_TOPO` 등 | 동일 클로저의 생성 캐시 | seed/config/topology 일부를 재사용. 전용 소유자나 독립 수명 객체가 아니라 여러 파일의 변수 |
| `window.__hpX` / `__hpRust` | `wasm-bridge.js`가 만든 planet 인스턴스 | planet 정적 상태와 해당 WASM 메모리의 인스턴스 수명 |
| render의 `x`, `window.__hpE` | `render.js` 클로저 / `extra-wasm.js` | render·extra 각각 별도 WASM 인스턴스와 메모리 |
| `__hpTileMod`와 타일 뷰 | `tile-store.js`, `09b-generate.js` | Module 객체는 캐시하나 allocation용 Instance는 호출/월드별 생성. `tile_alloc`은 `KEEP`에 저장하고 반환 뷰를 사용. 명시적 해제 경로는 조사한 코드에서 확인 못함 |
| `__rsGeo`, `__rsL`, `__rsR`, `__rsA` | present와 renderer 사이 | Three geometry/arrays를 renderer가 읽음. generation token 변경 때 이전 참조를 지움 |

### Rust 인스턴스 상태

PR #2 head에는 `static mut` 선언이 없다. 대부분 `Mutex`의 WASM 인스턴스 내부 상태이고, thread-local도 있다. 다만 `core_defs::C`는 `UnsafeCell<[f64;2030]>`로, `hp_c_ptr`가 가변 포인터를 내준다.

| 소유 영역 | 상태명 (PR #2 head 코드) | 소유 데이터·현재 수명 특성 |
|---|---|---|
| `core_defs` | `C`, `CLIM`, `FW`, TLS `RNG_STATE` | 상수, 단일 ID 기후 48칸/타일, `FieldWorld`, 난수 상태 |
| `grid` | `IN`, `V`, `F`, `BUF`, `I` | icosahedron 입력/정점/면, 커널 입출력 버퍼 |
| `color_maps` | `GRID`, `GRID_F`, `GRID_VF`, `JIT`, `GLAC`, `WR_PRE`, `WORLD_STORE`, `PLATE_GRID` | 격자/지형 scratch와 최종 packed World columns |
| `plates_driver` | `PLATE_NB`, `PICK`, `COARSE`, `DONE`, `COARSE_F` | 판 인접, 선택 정점/이웃, coarse lattice/cache |
| `rain_names` | `MAPS_JSON`, `PL_OUT`, `VG_OUT` | 이름 맵 JSON, 판·화산 출력 |
| `river_graph_finish` | `SEGQ`, `RG_JSON`, `RG_OUT`, `RG_SLOPE`, `RS_OUT`, `TS_OUT`, `ES_OUT`, `STORE`, `STORE_SCRATCH`, `NB`, `TILE`, `RGT`; TLS `OLD_CLIMATE`, `ES_KEY` | 강 그래프/단계 출력, 생성 scratch·이웃·타일 필드, split 강 버퍼 |
| 나머지 planet | `crust_map::{CR_OUT,VO_OUT}`, `relief::RL_OUT`/TLS `RL_KEY`, `mesh_buffers::OUT`, `tile_pack::PACK`, `memstat::{LIVE,PEAK,A}` | 계산 단계·메시·타일 패키지 출력, 메모리 계측 |
| 부가 모듈 | `extra::{B,T,P,R,O,S}`, `tile_store::KEEP`, `render` TLS `R,L,P,C,I,IN,MVP,RAY`, `water_flow::M_JSON` | 보조 커널, 타일 할당 보관소, 렌더 scratch, 상수 JSON |

각 Rust 상태는 해당 WASM 인스턴스가 살아 있는 동안 공유되고, 일부 Vec/String은 다음 생성/커널 호출에 의해 교체된다. 앱은 현재 기본적으로 planet 인스턴스 하나와 현재 월드 하나를 가정한다. 서로 다른 WASM crate/instance의 상태·메모리는 별개다. 반환 포인터는 인스턴스 선형 메모리 주소일 뿐, 별도 수명/소유권 핸들은 아니다. `memory.grow`는 기존 JS typed-array view를 detach/무효화할 수 있다. JS `.slice()` 복사본은 WASM 메모리 수명에서 분리되지만, zero-copy view와 지연 getter는 인스턴스·저장소 수명에 묶인다.

## 4. 순환 의존과 과도한 결합 요약

1. JS 파일 경계가 런타임 코드 결합일 뿐이다: 동기 XHR + 문자열 연결 + 단일 init 클로저. 선언/사용 관계와 순환을 import 그래프로 검증할 방법이 없다.
2. 03↔04 기후/레이어 순환, 09b↔09d의 생성/서비스 역참조, 서비스↔`LAST`/전역 Rust helper, 렌더↔`window.__rs*` 전역 브리지가 서로 다른 책임을 공유한다.
3. Rust는 `color_maps`, `fire_biome`, `relief`, `river_graph_finish`가 상호 참조하고, `river_graph_finish`가 계산 단계·세계 저장소·ABI 포인터를 모두 모으는 허브다.
4. `LAST` 하나에 설정, T 레코드, 메시 선택용 파생 데이터, snapshot, 캐시가 붙어 서비스의 소유자이자 전역 상태가 됐다. “거대한 World 객체”로 옮기는 것은 해결이 아니다. 필요한 저장소를 기능/수명 별로 나누고 ID/버전 계약을 둬야 한다.
5. 모듈 전역 `Mutex`로 Rust `static mut` 경합은 완화됐지만, 모든 도메인 상태가 단일 활성 월드에 붙는 의미상의 소유권 문제와 pointer-return lifetime 계약은 남아 있다.

## 5. 목표 구조 및 단계별 PR 계획

제안 방향: 파일 이동/크레이트 분리 없이 JS에서 명시적 named import/export를 사용한다. 거대한 `AppContext`나 `World`를 만들지 않는다. 각 모듈은 좁은 API를 export하고, 설정·화면·생성 캐시·planet 결과·메시·렌더 상태는 서로 다른 소유자/수명으로 둔다. PR 하나에 목표 하나만 넣고 알고리즘/성능 최적화는 구조 변경과 분리한다.

### ① JS ES 모듈화 — PR 1

- `index.html`, `js/app.js`, `js/app/*.js`, 필요한 JS 브리지 경계만 변경. 앱 17조각의 동기 XHR/문자열 조립을 제거하고 정적 import/export로 연결한다.
- 공유 변수를 모듈 내부 소유로 이동하고 외부 소비자에게 좁은 named API만 export한다. 먼저 의존 그래프를 실제 사용 기준으로 정리하고 03/04 cycle 등은 helper/API 경계를 재배치해 제거한다. 알고리즘·상태 의미 변경은 포함하지 않는다.
- 검증: `node tools/test.js all`, `node tools/gen-node.js .`; XHR 조립 제거와 ESM 진입점/의존 관계 확인. 화면은 브라우저를 쓰지 않으므로 미검증.

### ② Rust FFI 분리 — PR 2

- 새 크레이트나 전면 이동 없이 기존 `rust/planet.rs`/모듈 경계에서 ABI adapter를 분리한다. `#[no_mangle] extern "C"`/`hp_*`는 인자 검증·slice 변환·에러/결과 변환만 하는 얇은 진입점으로 제한하고, 내부 호출은 Rust 타입의 비-FFI API를 사용하게 한다.
- 외부 export 이름/호출 규약은 이 PR에서 유지한다. 내부 hp_* 직접 호출을 안전한 내부 함수로 치환하고, pointer-return API에 버퍼 소유자와 유효 시점 계약을 명시한다. 저장소 소유권 변경은 ③에서 한다.
- 검증: `node tools/test.js all`, `node tools/build-wasm.js --verify`, `node tools/compare.js --all`을 커밋 전에 수행. 결과 차이가 없고 기준값은 변경하지 않는다. 성능 영향이 확인되면 `node tools/compare.js --bench`와 `node tools/profile.js`.

### ③ 상태 소유권 정리 — PR 3

- 한 개의 거대 `World` 객체로 통합하지 않는다. `WORLD_STORE`, 기후 저장소, 판/격자 캐시, 강 단계, mesh output, pick state를 데이터 종류와 재사용 기간에 따라 소유 모듈로 나눈다. 생성 산출물은 불변 snapshot/명시적 버퍼로 넘기고 재사용 scratch는 소유자 내부에 둔다.
- 저장소 교체·해제와 generation/world ID 유효성을 명시한다. raw 포인터 대신 가능한 경로에서 slice/typed result를 반환하고, zero-copy가 필요한 구간은 동기 호출 안에서만 빌리고 즉시 복사한다. WASM 인스턴스 수명과 `memory.grow` 제한을 계약에 넣는다.
- 검증: `node tools/test.js all`, `node tools/compare.js --all` 커밋 전. 버퍼/메모리 효율에 영향이 있으면 bench/profile, 메모리 누수/재생성 반복 검증. 성능 기준선은 변경하지 않는다.

### ④ PlanetService의 LAST 의존 제거 — PR 4

- `PlanetService`의 구현/호출 API가 전역 `LAST`를 읽지 않게 한다. 월드 ID를 명시적 인자로 전달하고, 생성 결과는 기능별 store를 통해 찾는다. 선택/지도/색/범례/타일 정보 조회는 소유자에게 필요한 최소 데이터만 요청한다.
- 현재 단일 상주 월드 및 이전 ID의 `STALE_WORLD` 거부 동작은 유지한다. UI 쪽 장면 참조와 서비스의 도메인 상태를 분리한다. `LAST`라는 이름의 대체 거대 객체를 만들지 않는다.
- 검증: `node tools/test.js all`, `node tools/compare.js --all` 커밋 전. 타일정보·색·mesh·map/pick 관련 기존 check 경로도 포함. 브라우저에서의 상호작용/시각 결과는 미검증.

### ⑤ Web Worker 도입 — PR 5

- planet WASM 인스턴스와 생성/도메인 조회를 Worker가 소유한다. renderer/render WASM 및 UI는 main thread에 둔다. 모든 서비스 요청은 비동기 메시지로 바꾸고 반환은 plain data/typed arrays만 전달한다. WASM `memory.buffer` 전체를 보내지 않는다.
- 요청/응답에 `requestId`, `worldId`, `ok`와 `{code,message}` 오류를 포함한다. 이전 request/world 응답은 폐기한다. 단일 동기 WASM 계산은 중간 취소할 수 없으므로 terminate/recreate가 필요할 수 있고, 그때 캐시 소실을 트레이드오프로 기록한다.
- 검증: `node tools/test.js all`, worker RPC/오류/오래된 응답 폐기 테스트, `node tools/compare.js --all` 커밋 전. 비동기 경합·전송 비용·체감 성능 영향이 있으므로 `node tools/compare.js --bench`, `node tools/profile.js`도 실행. 브라우저 Worker/WebGL 렌더 확인은 이 세션에서 금지되어 미검증으로 표시한다.

### 모든 단계의 완료 조건

- PR 하나는 하나의 단계 목표만 포함한다. ①과 ②는 별도 PR이며 구조 변경과 알고리즘/성능 변경을 섞지 않는다.
- 매 단계 `node tools/test.js all` 통과. 기준값 변경 없이 실패 원인을 먼저 분석한다.
- 구조 변경이 결과를 바꾸지 않는다는 기준은 `node tools/compare.js --all`로 작업 트리와 HEAD를 비교하며 커밋 전에 수행한다.
- 실제 브라우저 렌더링/상호작용을 실행하지 않은 결과는 반드시 “미검증”이라고 표기한다.

## 확인하지 못한 점

- 조사 과정에서 런타임·브라우저·빌드·테스트를 수행하지 않아 실제 실행 중 동기 호출 빈도, 전송 비용, 포인터가 무효화되는 정확한 호출 순서, Worker 스케줄링/화면 결과는 확인하지 않았다.
- `tile-store.js`는 Module만 캐시하고 Instance를 생성별로 만들며 `KEEP`에 할당을 보관한다. Instance/Memory의 GC와 retained typed-array buffer 관계, 장기 재생성 시 메모리 반환은 코드 정적 분석만으로 확정하지 못했다.
- 앱 조각의 완전한 JS 의존 그래프는 shared lexical scope와 선언 순서 결합 때문에 코드에서 자동으로 명시돼 있지 않다. ESM PR에서 import/export를 고정하기 전에 이름의 실제 정의/사용을 모듈별로 확정해야 한다.
