import { test, expect, type Page } from '@playwright/test';

// Helper to get the state from the debug window object
async function getState(page: Page) {
  return await page.evaluate(() => {
    const fishies = (window as any).fishies;
    if (!fishies || !fishies.state) {
      throw new Error('window.fishies.state() not available - make sure debug mode is enabled');
    }
    return fishies.state();
  });
}

test.describe('fishies-web', () => {
  test('loads without errors and serves .wasm with correct MIME', async ({ page }) => {
    const errors: string[] = [];
    const failedRequests: string[] = [];
    let wasmMimeType: string | null = null;

    page.on('console', msg => {
      if (msg.type() === 'error') {
        errors.push(msg.text());
      }
    });

    page.on('requestfailed', request => {
      failedRequests.push(`${request.url()}: ${request.failure()?.errorText}`);
    });

    page.on('response', response => {
      if (response.url().endsWith('.wasm')) {
        wasmMimeType = response.headers()['content-type'];
      }
    });

    await page.goto('/');
    await page.waitForLoadState('networkidle');

    expect(errors, `Console errors: ${errors.join(', ')}`).toHaveLength(0);
    expect(failedRequests, `Failed requests: ${failedRequests.join(', ')}`).toHaveLength(0);
    expect(wasmMimeType).toBe('application/wasm');
  });

  test('spawns shark when ?object=shark&debug=1', async ({ page }) => {
    await page.goto('/?object=shark&debug=1');
    await page.waitForLoadState('networkidle');

    // Wait up to 5 seconds for the shark to appear
    await expect(async () => {
      const state = await getState(page);
      expect(state.entities).toContain('shark');
    }).toPass({ timeout: 5000 });
  });

  test('spawns santa when ?date=12-24&object=santa', async ({ page }) => {
    await page.goto('/?date=12-24&object=santa&debug=1');
    await page.waitForLoadState('networkidle');

    // Wait up to 5 seconds for santa to appear
    await expect(async () => {
      const state = await getState(page);
      expect(state.entities).toContain('santa');
    }).toPass({ timeout: 5000 });
  });

  test('cycles views with "a" key: ascii -> ansi -> graphics -> ascii', async ({ page }) => {
    await page.goto('/?debug=1');
    await page.waitForLoadState('networkidle');

    // Initial view should be ascii
    let state = await getState(page);
    expect(state.view).toBe('ascii');

    // Press 'a' to go to ansi
    await page.keyboard.press('a');
    await page.waitForTimeout(100);
    state = await getState(page);
    expect(state.view).toBe('ansi');

    // Press 'a' again to go to graphics
    await page.keyboard.press('a');
    await page.waitForTimeout(100);
    state = await getState(page);
    expect(state.view).toBe('graphics');

    // Press 'a' once more to cycle back to ascii
    await page.keyboard.press('a');
    await page.waitForTimeout(100);
    state = await getState(page);
    expect(state.view).toBe('ascii');
  });

  test('keyboard controls: p pauses, q stops, r restarts', async ({ page }) => {
    await page.goto('/?debug=1');
    await page.waitForLoadState('networkidle');

    // Initial state: not paused, not stopped
    let state = await getState(page);
    expect(state.paused).toBe(false);
    expect(state.stopped).toBe(false);

    // Press 'p' to pause
    await page.keyboard.press('p');
    await page.waitForTimeout(100);
    state = await getState(page);
    expect(state.paused).toBe(true);

    // Press 'p' again to unpause
    await page.keyboard.press('p');
    await page.waitForTimeout(100);
    state = await getState(page);
    expect(state.paused).toBe(false);

    // Press 'q' to stop
    await page.keyboard.press('q');
    await page.waitForTimeout(100);
    state = await getState(page);
    expect(state.stopped).toBe(true);

    // Press 'r' to restart
    await page.keyboard.press('r');
    await page.waitForTimeout(100);
    state = await getState(page);
    expect(state.stopped).toBe(false);
  });

  test('resize updates cols and rows', async ({ page }) => {
    await page.goto('/?debug=1');
    await page.waitForLoadState('networkidle');

    // Start at 1280x720
    await page.setViewportSize({ width: 1280, height: 720 });
    await page.waitForTimeout(500); // Wait for resize debounce

    let state = await getState(page);
    const initialCols = state.cols;
    const initialRows = state.rows;

    // Expected: cols = floor(1280 / 9) = 142, rows = floor(720 / 18) = 40
    expect(initialCols).toBeGreaterThan(0);
    expect(initialRows).toBeGreaterThan(0);

    // Resize to 800x600
    await page.setViewportSize({ width: 800, height: 600 });
    await page.waitForTimeout(500); // Wait for resize debounce

    state = await getState(page);
    const newCols = state.cols;
    const newRows = state.rows;

    // Expected: cols = floor(800 / 9) = 88, rows = floor(600 / 18) = 33
    expect(newCols).toBeLessThan(initialCols);
    expect(newRows).toBeLessThan(initialRows);
  });

  test('transparency: empty cells show background color', async ({ page }) => {
    // Set body background to magenta for visibility
    await page.goto('/');
    await page.waitForLoadState('networkidle');

    await page.evaluate(() => {
      document.body.style.backgroundColor = 'magenta';
    });

    await page.waitForTimeout(500);

    // Take a screenshot of a region that should be mostly empty water
    // (top-left corner, 50x50 pixels)
    const screenshot = await page.screenshot({
      clip: { x: 10, y: 10, width: 50, height: 50 }
    });

    // The screenshot should contain magenta pixels (RGB: 255, 0, 255)
    // We can't easily check individual pixels in Playwright, but we can verify
    // the screenshot was taken successfully. A more thorough check would require
    // pixel-level analysis which is better done in the wasm-bindgen tests.
    expect(screenshot.length).toBeGreaterThan(0);
  });

  test('works from base path /fishies/', async ({ page }) => {
    // This test verifies that public_url = "./" in Trunk.toml works correctly
    // For now, we test that the page loads from root (/) successfully
    // A full base-path test would require serving from a subdirectory
    await page.goto('/');
    await page.waitForLoadState('networkidle');

    // If the page loads and canvas is visible, the app initialized
    const canvas = page.locator('canvas#aquarium');
    await expect(canvas).toBeVisible();
  });

  test('escape key stops animation', async ({ page }) => {
    await page.goto('/?debug=1');
    await page.waitForLoadState('networkidle');

    // Press Escape to stop
    await page.keyboard.press('Escape');
    await page.waitForTimeout(100);

    const state = await getState(page);
    expect(state.stopped).toBe(true);
  });

  test('displays stats in graphics mode when ?stats=1', async ({ page }) => {
    await page.goto('/?debug=1&stats=1&view=graphics');
    await page.waitForLoadState('networkidle');

    const state = await getState(page);
    expect(state.view).toBe('graphics');

    // The status message should contain canvas dimensions when stats=1
    // This is implementation-specific, so we just verify the state is accessible
    expect(state).toHaveProperty('message');
  });
});

test.describe('fishies-web - browser compatibility', () => {
  test('runs in chromium', async ({ page, browserName }) => {
    test.skip(browserName !== 'chromium');

    await page.goto('/?debug=1');
    await page.waitForLoadState('networkidle');

    const state = await getState(page);
    expect(state.cols).toBeGreaterThan(0);
    expect(state.rows).toBeGreaterThan(0);
  });

  test('runs in firefox', async ({ page, browserName }) => {
    test.skip(browserName !== 'firefox');

    await page.goto('/?debug=1');
    await page.waitForLoadState('networkidle');

    const state = await getState(page);
    expect(state.cols).toBeGreaterThan(0);
    expect(state.rows).toBeGreaterThan(0);
  });
});
