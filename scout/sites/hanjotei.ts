import {chromium} from 'playwright';

export async function scrape() {
    const browser = await chromium.launch({ headless: true });
    const context = await browser.newContext({
        userAgent: 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36',
    });
    const page = await context.newPage();

    try {
        await page.goto("https://www.hanjotei.jp/", { waitUntil: 'networkidle' });

        return { success: true };

    } catch (err) {
        return { success: false, error: err instanceof Error ? err.message : String(err) };
    } finally {
        await browser.close();
    }
}
