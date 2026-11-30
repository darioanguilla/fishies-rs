# fishies in a browser (WebAssembly)

The `web/` crate compiles fishies to WebAssembly, letting you run the aquarium in a browser.

## Local development

### Prerequisites

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
```

### Dev server with hot reload

```bash
cd web
trunk serve --open
```

Opens http://127.0.0.1:8080 with automatic recompilation.

### Production build

```bash
cd web
trunk build --release
```

The output is in `web/dist/`. Serve it with any static file server:

```bash
python -m http.server -d web/dist 8000
# or
npx http-server web/dist -p 8000
```

Then open http://localhost:8000.

## URL parameters

- `?object=<name>`: always spawn that object (e.g. `?object=shark`)
- `?date=MM-DD` or `?date=YYYY-MM-DD`: pretend today is that date (for seasonal visitors)
- `?view=ascii|ansi|graphics`: start in that mode
- `?stats=1`: show entity count
- `?debug=1`: expose `window.fishies.state()` → JSON {view (`ascii`|`ansi`|`graphics`), paused, stopped, cols, rows, entity_count, entities (names of the random objects on screen, as `?object=` spells them), message}

Examples:
- http://127.0.0.1:8080/?object=santa&date=12-24
- http://127.0.0.1:8080/?view=graphics&stats=1

## Keyboard controls

- `a`: cycle through ASCII, ANSI, and Graphics modes
- `p`: pause / resume
- `r`: rebuild the aquarium (new random scene)
- `q` or `Esc`: stop (press `r` to restart)

## Tests

### Unit tests (native)

```bash
cargo test -p fishies-web
```

Runs pure Rust tests for `params.rs`, `app.rs`, `draw.rs` (25 tests).

### Wasm tests (browser headless)

Requires Chrome/Chromium and chromedriver (or Firefox + geckodriver).

**Install wasm-bindgen-cli** (version must match Cargo.lock):

```bash
cargo install wasm-bindgen-cli --locked
```

**Install browser driver**:

- Chrome: download [chromedriver](https://chromedriver.chromium.org/downloads), add to PATH
- Firefox: `cargo install geckodriver` or download [geckodriver](https://github.com/mozilla/geckodriver/releases)

**Run tests**:

```bash
cd web
cargo test --target wasm32-unknown-unknown
```

Runs `tests/browser.rs` in a headless browser (13 test cases).

### End-to-end tests (Playwright)

Requires Node.js.

```bash
cd web/e2e
npm ci
npx playwright install --with-deps chromium firefox
```

Then build the app and run tests:

```bash
cd ..
trunk build --release
cd e2e
npx playwright test
```

The tests serve `../dist` on port 8080 and reuse a server already listening
there. While `trunk serve` is running it holds that port and rewrites `dist/`
with debug builds (whose live-reload script reloads the page mid-test and logs
console errors), so build into another directory and pick another port:

```bash
cd .. && trunk build --release --dist ../target/e2e-dist && cd e2e
E2E_PORT=8091 E2E_DIST=../../target/e2e-dist npx playwright test
```

View HTML report: `npx playwright show-report`.

**Test coverage**: page load, .wasm MIME, object spawning, view cycling, keyboard, resize, transparency, base path support (11 test cases on Chromium and Firefox).

## Manual testing checklist

- [ ] The three modes (`a` key)
- [ ] `p` (pause), `r` (rebuild), `q` (stop)
- [ ] Window resize rebuilds the aquarium
- [ ] Transparency: change the page background color in browser DevTools, the water stays transparent
- [ ] Seasonal visitor: `?date=12-24&object=santa` shows Santa
- [ ] No errors in browser console (Chrome/Edge and Firefox)

## Deploying to a server

### Requirements

- Static file hosting (nginx, Apache, Cloudflare Pages, GitHub Pages, etc.)
- MIME type `application/wasm` for `.wasm` files
- HTTPS recommended (required for some browser features)

### Cache headers

- **Files with hashes** (e.g. `fishies-*.js`, `*.wasm`): long cache (`max-age=31536000, immutable`)
- **`index.html`**: no cache (`no-cache` or `max-age=0`)

Trunk automatically names JS/wasm with content hashes, so old versions won't break.

### nginx example

```nginx
server {
    listen 443 ssl http2;
    server_name fishies.example.com;

    root /var/www/fishies;
    index index.html;

    # Serve .wasm with correct MIME
    location ~ \.wasm$ {
        types { application/wasm wasm; }
        expires max;
        add_header Cache-Control "public, immutable";
    }

    # Cache JS/CSS with hashes
    location ~ -[0-9a-f]{16}\.(js|css)$ {
        expires max;
        add_header Cache-Control "public, immutable";
    }

    # Don't cache index.html
    location = /index.html {
        expires off;
        add_header Cache-Control "no-cache";
    }
}
```

### Apache example

```apache
<VirtualHost *:443>
    ServerName fishies.example.com
    DocumentRoot /var/www/fishies

    # MIME type for .wasm
    AddType application/wasm .wasm

    # Cache hashed assets
    <LocationMatch "-(0-9a-f){16}\.(js|css|wasm)$">
        Header set Cache-Control "public, max-age=31536000, immutable"
    </LocationMatch>

    # Don't cache index.html
    <Files "index.html">
        Header set Cache-Control "no-cache"
    </Files>
</VirtualHost>
```

### Subdirectory deployment

The app works in a subdirectory (e.g. `https://example.com/fishies/`) thanks to `public_url = "./"` in `Trunk.toml`. No configuration needed.

### GitHub Actions deploy (SSH rsync)

The workflow `.github/workflows/web.yml` has a `deploy` job that runs when:

1. `workflow_dispatch` with `deploy: true` input
2. `vars.WEB_DEPLOY_ENABLED == 'true'` (repository variable)

**Setup**:

1. Create environment `web-production` in repo settings (optional: add protection rule for manual approval)
2. Add secrets to the environment:
   - `WEB_DEPLOY_HOST`: SSH hostname
   - `WEB_DEPLOY_USER`: SSH username
   - `WEB_DEPLOY_PATH`: remote directory path (e.g. `/var/www/fishies`)
   - `WEB_DEPLOY_SSH_KEY`: private SSH key (PEM format)
   - `WEB_DEPLOY_KNOWN_HOSTS` (optional): `ssh-keyscan <host>` output
3. Set repository variable `WEB_DEPLOY_ENABLED=true`

The job runs `rsync -az --delete` to sync `web/dist/` to the server.

**Manual trigger** (after merging to master and the workflow exists there):

```bash
gh workflow run web.yml -f deploy=true
```

### Alternative deploy targets

To deploy to **GitHub Pages**, **Cloudflare Pages**, or **AWS S3**, replace the `deploy` job in `web.yml`:

**GitHub Pages** (example):

```yaml
deploy:
  if: inputs.deploy && vars.WEB_DEPLOY_ENABLED == 'true'
  runs-on: ubuntu-latest
  environment:
    name: github-pages
    url: ${{ steps.deployment.outputs.page_url }}
  permissions:
    pages: write
    id-token: write
  steps:
    - uses: actions/download-artifact@v4
      with: { name: fishies-web, path: dist }
    - uses: actions/upload-pages-artifact@v3
      with: { path: dist }
    - id: deployment
      uses: actions/deploy-pages@v4
```

**Cloudflare Pages** (use `cloudflare/wrangler-action`), **AWS S3** (use `aws-actions/configure-aws-credentials` + `aws s3 sync`).

### Rollback

To rollback: download an older `fishies-web` artifact from a previous successful run, then re-run the deploy job pointing to that artifact.

## Troubleshooting

**`.wasm` file is not loading**: check browser DevTools Network tab, ensure MIME type is `application/wasm` (not `application/octet-stream`).

**Blank screen, errors in console**: run `trunk serve` locally and check the output. Common issues:
- Missing `wasm32-unknown-unknown` target: `rustup target add wasm32-unknown-unknown`
- Outdated trunk version: `cargo install --locked trunk --force`

**Tests fail in CI**: check that chromedriver version matches the Chrome version on the runner. GitHub Actions runners update Chrome automatically, but `wasm-bindgen-test-runner` may need a compatible chromedriver.

**E2E tests timeout**: ensure `trunk build --release` completed successfully and `web/dist/` exists before running Playwright.
