# 육각 타일 지구

단일 `index.html` 파일을 기능별 폴더 구조로 분리한 프로젝트입니다.
원본 로직, 스타일, Rust 소스, WebAssembly 바이너리, 텍스처를 그대로 유지하면서 유지보수하기 쉽게 나눴습니다.

## 폴더 구조

```
hex-planet/
├── index.html                  # HTML 구조 및 CSS/JS 로드 순서 정의
├── css/
│   ├── base.css                # 기본 변수·레이아웃·반응형 스타일
│   ├── overrides.css           # 하단 바·지도·패널 세부 보정 스타일
│   └── ui-v3.css               # UI v3 하단 컨트롤 바 스타일
├── js/
│   ├── config.js               # 전역 상수(__C, DV, CHG) 및 localStorage 초기화
│   ├── diagnostics.js          # 런타임 오류 진단 훅
│   ├── wasm-data.js            # 빌드된 WASM(base64) 데이터
│   ├── render.js               # 자체 WebGL2 렌더러 및 render WASM 연결
│   ├── tile-store.js           # 타일 배열 Rust 메모리 보관소 연결
│   ├── wasm-bridge.js          # 행성 생성 WASM 인스턴스 및 JS 브릿지
│   ├── textures.js             # 지형 텍스처 8종(data URI) 및 사전 로딩
│   ├── vendor/
│   │   └── three.min.js        # Three.js r128 경량 번들
│   ├── app.js                  # 메인 애플리케이션 로직
│   └── ui/
│       ├── advanced-settings.js # 고급 설정 패널
│       ├── layout-controls.js   # 지도 확대·UI 숨기기·분류 탭·초기 뷰
│       └── ui-v3.js             # UI v3 하단 한 줄 컨트롤러
└── rust/                       # 참고 및 재빌드용 Rust 원본 (런타임 미로드)
# rust/extra.rs → js/extra-wasm.js (실행 시 로드)
    ├── planet.rs
    ├── render.rs
    └── tile_store.rs
```

## 실행 방법

- `index.html`을 브라우저에서 바로 열거나 로컬 정적 서버(예: `python3 -m http.server`)로 실행할 수 있습니다.
- `file://` 환경에서도 CORS 오류 없이 동기 로드되도록 WASM(`js/wasm-data.js`)과 텍스처(`js/textures.js`)는 JS 파일 형태로 분리했습니다.

## 분리 시 변경된 최소 항목

원본 동작을 그대로 유지하기 위해 아래 3가지 참조만 `document.getElementById(...).textContent`에서 `window.__HP_WASM_B64`로 바꿨습니다.

- `js/render.js` → `window.__HP_WASM_B64.render`
- `js/tile-store.js`, `js/app.js` → `window.__HP_WASM_B64.tile`
- `js/wasm-bridge.js` → `window.__HP_WASM_B64.planet`

## 분리 구조 (고칠 파일 찾기)
- `js/app/NN-이름.js`: 화면 코드. `js/app.js` 가 번호 순서로 이어 실행합니다. 파일 하나만으로는 실행되지 않고 변수를 공유합니다. 새 조각은 `js/app.js` 목록에도 추가하세요. 웹 서버(GitHub Pages 등)에서만 열립니다.
- `rust/planet/이름.rs`: 계산 코드. `rust/planet.rs` 의 모듈입니다. 의존 관계는 `rust/ARCHITECTURE.md`. 빌드 명령 대상은 그대로 `rust/planet.rs` 입니다.
