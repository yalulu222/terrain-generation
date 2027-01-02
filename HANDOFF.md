# 인수인계 (2027-01-01)

먼저 읽기: 이 문서 → `CLAUDE.md`(작업 규칙) → `docs/wasm-inventory.md`.

## 사용자와 작업 방식
- 한국어로 대화. 보고는 짧게, 결과부터. 안 된 것과 확인 못 한 것은 분명히 말한다.
- 처음 요청: "생성 시작부터 렌더링 직전까지 모두 러스트로". 아직 전부는 아니다.
- `CLAUDE.md`: 브라우저를 열지 않음, 고친 WASM 만 빌드, 시키지 않은 확인 작업을 덧붙이지 않음.

## 합의한 순서
1. 빌드 자동화: 완료
2. WASM 의존성 조사: 완료 (클릭·화면 전환 빈도는 미실측)
3. 진행 중
   1. 렌더러 재업로드 버그: 수정 완료, **브라우저 확인 대기**
   2. `PlanetService` 도입: **동기 호출까지 완료** (비동기화는 Worker 단계). `getTileInfo()` 완료(브라우저 확인됨). `getLayer()` 완료: Node 에서 색 23상태·정보창·해시 일치, 브라우저 확인됨. `getWorldSnapshot()` 은 **진행 중**: `pick()` 이 `LAST.T` 대신 복사본을 씀(브라우저 확인됨). 범례 통계 3종은 서비스 조회로 이전(`getBiomeStats`, `getClimateReport`, `getLandStats`, **브라우저 확인 대기**). 남았던 분포 그래프·지도·선택 메시·`generate()` 는 아래 "P0-4 완료" 에서 끝남
      - `getLayer()` 는 색 전용 경로. 메시 재생성 색은 `getMesh()` 의 `layer`
      - 화면 상태는 ViewState(`vs`)로 넘김
      - WASM 을 읽는 기존 헬퍼는 색칠 코드도 써서 제자리에 둠. Worker 이전 때 함께 옮겨야 함
      - Worker RPC 는 Promise 를 돌려주므로 그때 `pick()` 도 수정 필요
   3. 데이터 계약 확정: GenerationProgress, WorldSnapshot, MeshBuffers, TileInfo, LayerData, GenerationError. 전체 WASM 메모리 복사 금지, 대량 조회와 단일 조회 구분
   4. Worker 이전. WASM 인스턴스는 Worker 안에서 생성
      - 요청·응답 설계(미구현): 요청 `{requestId, worldId, tileId}`, 응답 `{requestId, worldId, ok, data}` 또는 `{requestId, worldId, ok:false, error:{code,message}}`
      - UI 는 마지막 `requestId` 만 반영. 타일 선택·선택 해제·재생성 때 증가. `worldId` 가 다르면 버림
      - 화면 종류(기온·강수 등)는 요청 시점이 아니라 응답을 그릴 때의 값을 사용
4. 그 뒤: `static mut` 제거, 큰 모듈 분리

Base64 방식은 당장 없애지 않는다. 직접 `.wasm` 로딩과 비교한 뒤 결정.

## 빌드와 검증
```sh
node tools/build-wasm.js --verify   # planet 빌드 + base64 반영 + 해시 6종 비교
node tools/test.js [quick|full]     # 통합 검사 (기본: 해시·범례·정보창, full: 색 23상태 추가)
cargo test --release -p planet     # Rust 네이티브 테스트 (분포 계산)
node tools/gen-node.js .            # 생성만 실행
node tools/check-colors.js         # 화면별 색 배열 23상태 바이트 비교 (약 1~2분, --dump 폴더 로 원본 저장)
node tools/check-legends.js        # 범례 통계 HTML 3종 비교
node tools/check-tileinfo.js       # 정보창 5,795개 비교 + TileInfo 독립성 검사 (일부러 바꾼 경우에만 --update)
```
Ubuntu 24.04 컨테이너에 Rust 가 없을 때:
```sh
apt-get update && apt-get install -y rustc-1.97 cargo-1.97 libstd-rust-1.97-dev-wasm32
export PATH=/usr/lib/rust-1.97/bin:$PATH
```
해시는 기본 설정의 지형·바이옴·강·메시·해안·선만 본다. 색 화면 전환, 입체 보기 끔, 실제 화면 픽셀은 검증하지 않는다.

## 지금까지 바뀐 것
- `hp_vert_colors`(view_color.rs): 판·지각·조산대·오각형 색, 꼭짓점 색 버퍼
- `hp_mesh_buffers`(mesh_buffers.rs) + `hp_mesh_normals`(grid.rs): 위치·인덱스·선·법선
- `hp_tile_pack`(tile_pack.rs): 타일 배열 26개 묶음, 범람원
- `hp_river_at`(river_query.rs): 타일 강 정보
- `RiverNetwork`, `RiverQuery` JS 클래스 삭제. `route()`(계절 유량)와 수계 상세 데이터도 없어짐. 필요하면 Rust 로 다시 만들 것
- Cargo 워크스페이스, `tools/build-wasm.js`, `tools/baseline.txt`
- `render.js`: `var n` → `var rn` (캐시 변수 가림 해결)

## 주의
- `render`, `tile_store`, `extra` 는 Cargo 컴파일만 확인. base64 는 원래 것 그대로.
- `gen-node.js` 의 강 해시는 타일마다 `riverLine` 을 부른다. 호출 횟수를 잴 때 빼야 한다.
- `README.md`, `STACK.md`, `rust/ARCHITECTURE.md` 는 새 파일들을 반영하지 않았다.
- `tools/wasm-inventory.py` 는 프로젝트 루트에서 실행하는 정적 조사 스크립트(이름 대조라 오탐 가능).

## 색상 경로 (getLayer 전에 알아둘 것)
- 강 표시가 켜져 있으면 기본 ↔ 기온·수증기·강수·해류 전환은 `build()` 로 메시까지 다시 만듦 (`riverVisible()` 이 달라짐)
- 색 전용 `recolor()`(색 계산은 `getLayer()`)는 기온↔수증기↔강수 전환, 또는 강을 끈 상태에서 탐
- 강 끔 + `recolor` 로 돌아온 기본 화면은 `build` 결과와 4바이트(최대 1) 다름. 원본부터 그랬고 원인은 미확인
- 색 기준은 정점 색만 다룸. 텍스처·선·화면 픽셀은 포함하지 않음

## 브라우저에서 확인할 것 (사용자)
- **색 전용 경로**: 기온 → 수증기 → 강수 → 기온, 그리고 강을 끄고 기본 ↔ 기온. 색이 바로 바뀌는지
- 타일 클릭 정보창: 육지·바다·호수·강 × 기본·기온·수증기·강수·해류 화면
- 판·기온·강수 화면 전환 시 색이 바로 바뀌는지, 기본 화면 복귀
- 시드 변경 시 지형·음영·강 갱신

## 2027-01-01 아키텍처 보고서 후속
- 완료: P0-1(4개 WASM 재빌드, test.js full, cargo test, check-scenarios), P0-2(GPU 버퍼), `buildNow()` → `releaseScene` / `generateWorld` / `presentWorld`, 미사용 JS 선언·브리지 4개·Rust export 4개 삭제
- 보고서 정정: `__hpRing`, `WaterAccess` 는 사용 중
- 남음: P0-3 나머지, ES Modules, Worker, static mut, 모듈 분리, P2 (P0-4 는 아래 "P0-4 완료")
- P0-3 일부: 생성·조회·색 코드는 `WC`(WorldConfig)만 읽음 (`tools/check-config.js`). 남음: DV·CHG·__C 포함, 캐시와 `sea`·`WORLD` 전역 제거
- P0-4 추가: 타일 고르기·선택 메시·지도 픽셀·지도 강을 PlanetService 로 이전 (`pickTile`, `getTileMesh`, `renderMap`, `getMapRivers`, 검사 `tools/check-pick-map.js`).
- P0-4 추가: 메시 조립을 `buildMeshData()` 로 분리, 검사 `tools/check-mesh.js`
- 미확인: 192단계 해시(`check-scenarios.js --all`), 실제 브라우저 화면

## P0-4 완료 (2027-01-01)
- `buildNow()` → `generate(cfg,vs)` + `present(snapshot,mesh,layer,vs)`. `present` 는 PlanetService·WASM·생성 전역을 읽지 않음 (`tools/check-view.js` 가 `LAST`·`WC`·`CT`·`__C` 를 비우고 30개 화면 상태로 검사).
- 범례·분포 그래프 값은 `LayerData.info` 로 전달 (`layerInfo`). `setInfo(vs,info,map)` 와 범례 함수는 받은 값만 그림. 계약은 `docs/contracts.md`.
- planet 레코드 `LAST` 는 planet 쪽 코드에서만, 화면 코드는 `SCR{worldId,carve}` 와 서비스 조회를 씀.
- 스냅샷을 생성 때마다 만든다(전에는 첫 선택·지도 때). 192단계 메모리·시간은 미측정.
- 남은 의존성 (Worker 전에 처리):
  - 지도·물감 지구본·타일 선택·화면 전환은 UI 에서 PlanetService 를 동기 호출. 비동기화 필요
  - 시작 때 `__C` 로 만든 색표·범례 표(`BIO`, `TMPS`, `LEGEND_STOPS`, `LC5` 등)를 화면과 planet 이 함께 씀. `riverText`·`pick` 의 문구 기준 상수도 `__C` 를 직접 읽음
  - `recolor`·`setView` 는 화면 배열(`globe.children[0]`)과 UI 값(`seed`, `level`)을 읽음
  - planet 쪽 `fireSim`, `report`, `lc5`, `landDist`, `computeLayer`, `densityValues` 는 `LAST` 를 직접 읽음
  - WASM `static mut`, ES Modules, 모듈 분리
- 미확인: 브라우저 화면, 192단계 해시.

## worldId 리팩터링 (리팩터링 계획 2번, 2027-01-01)
- `main` 에 적용 완료 (커밋 6c4acea).
- 내용: `WORLD` → `PlateStageCache`, 월드 조회는 첫 인자로 `worldId`, 이전 ID 는 `STALE_WORLD` 예외. 상주 월드 1개, `LAST` 는 활성 월드의 화면 참조.
- 여러 월드 동시 보관은 미구현 (WASM 저장소가 하나).
- 남음: 조회 쪽의 `__C` 전역 읽기, WASM `static mut`.
- 미확인: 브라우저 화면, 192단계 해시, `PlateStageCache` 적중 시 이전 최종 `sea` 가 다음 생성 입력이 되는지(실행 순서 의존 가능성).

## WASM 성능 (2027-01-02)
- `hp_carve` 힙을 (f32,u32) + bottom-up pop 으로, 인접 목록을 u32 로 바꿈. pop 순서가 같아 출력 동일.
- `hp_stress_kernel` 72회 확산을 타일당 6성분 묶음으로 바꿈. 출력 동일.
- priority-flood 에 FIFO 를 섞는 방식은 **쓰지 않음**: 동점 순서가 바뀌어 해시 6종이 달라지고 강 줄기가 381 → 377.
