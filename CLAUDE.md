이어받는 작업이면 `HANDOFF.md` 를 먼저 읽는다.

# 작업 규칙

- 브라우저를 열지 않는다. 렌더링, 스크린샷 비교 금지.
- 확인은 빌드와 `node tools/gen-node.js .` 로 한다.
- "실행하지 마"라고 하면 아무것도 실행하지 않는다. 빌드까지만 한다.
- 고친 WASM 모듈만 빌드한다.
- 고정 대기(sleep, 고정 timeout 대기)를 넣지 않는다. 끝나면 바로 종료한다.
- 시키지 않은 확인 작업을 덧붙이지 않는다.
- 보고는 짧게, 결과부터.

## 빌드

```sh
node tools/build-wasm.js --verify      # planet 빌드, base64 반영, 해시 검증
node tools/build-wasm.js render        # 고친 모듈만 (render, tile_store, extra)
```

생성 결과를 일부러 바꾼 경우에만 `tools/baseline.txt` 를 갱신한다.

## 도구

```sh
node tools/compare.js          # 작업 트리 vs HEAD: 해시 + 판 버퍼 + World 저장소 모든 열 (--all 설정 18개)
node tools/compare.js --bench  # 같은 두 빌드의 시간 중앙값
node tools/profile.js          # WASM 함수별 CPU 시간
node tools/test.js all         # 검사 전부 (3분 안팎)
```

- 결과를 바꾸지 않는 Rust 수정은 `compare.js` 로 확인한다. 도구들은 임시 폴더에서 빌드해 저장소의 base64 를 건드리지 않는다.
- Rust 를 고치면 `cargo fmt --all` (rustfmt 가 없으면 `apt-get install rustfmt-1.97`).
- 작업 시작과 전달 전에 원격 루트에 남은 `.patch` 가 있는지 확인하고, 있으면 먼저 알린다.

## 전달 방식 (사용자는 아이폰만 사용)

- 터미널 명령(`git apply`, `git push`)을 사용자에게 시키지 않는다.
- 변경은 `.patch` 파일 하나로 준다. 사용자가 `github.com/yalulu222/terrain-generation/upload/main` 에 올리면 워크플로가 적용 → 검사 → 커밋 → Pages 배포를 한다.
- 작업 전에 `git fetch` 로 최신 `origin/main` 을 받고 그 위에서 만든다. 앞서 준 패치가 적용됐는지도 확인한다.
- 전달 전에 새 클론에서 `git apply --check` 를 한다. 패치 파일 이름은 작업마다 다르게 짓는다.
- zip(`hex-planet.zip`, 최상위 폴더 `hex-planet/`)은 패치가 안 될 때만. 파일 삭제는 반영되지 않는다. 같은 변경을 zip 과 패치로 둘 다 올리지 않게 안내한다.
- `.github/workflows/` 는 패치·zip 으로 못 바꾼다. 사용자가 GitHub 웹에서 직접 붙여넣는다.
- 워크플로는 `node tools/test.js` (해시·범례·정보창)만 돌린다. 색·메시·지도 등 나머지 검사는 전달 전에 직접 돌린다.
- 적용이나 검사가 실패하면 올린 패치 파일을 저장소에서 지우라고 안내한다.
- `main` 에 올리면 바로 배포된다는 것과, 브라우저에서 확인 못 한 것을 말한다.
- 검사 실패 시 기준값을 바꾸지 말고 원인부터 분석한다.

## WASM 을 뺀 패치

`.github/workflows/extract-zip.yml` 에 `rustup toolchain install` 단계가 있으면, Rust 를 고친 패치에서 `js/wasm-data.js`, `js/extra-wasm.js` 를 뺀다. 워크플로가 빌드한다. 단계가 없으면 지금처럼 넣는다.
