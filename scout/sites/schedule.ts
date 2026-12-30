import type {Page} from 'playwright';
import type {RenderUpdate} from '../compiled_proto/scout';

// The live feed's robots refusal prevented verification of populated markup.
// This deliberately narrow contract has synthetic coverage only. Never treat
// the initial blank .schedule container as a confirmed empty month.
export async function readSchedule(page: Page): Promise<RenderUpdate> {
    const articles = page.locator('.schedule article:visible');
    const block = page.locator('input[type=password]:visible, iframe[src*="captcha"]:visible')
        .or(page.getByText(/^(?:access denied|captcha|アクセス制限|ログインが必要です)$/i));
    await articles.or(block).first().waitFor({state: 'visible', timeout: 30_000});
    if (await block.count()) return {blocked: {}};
    const shows = await articles.evaluateAll(nodes => {
        if (!nodes.length || nodes.length > 512) throw new Error('Invalid listing count');
        return nodes.map(node => {
            const field = (selector: string) => {
                const fields = node.querySelectorAll<HTMLElement>(selector);
                const el = fields[0];
                if (!el || fields.length !== 1 || !el.checkVisibility({opacityProperty: true, visibilityProperty: true}))
                    throw new Error('Missing visible field');
                return el.innerText.trim();
            };
            const title = field('h2, h3, h4');
            const start = field('time').match(/^(\d{4})年(\d{1,2})月(\d{1,2})日\s*開演\s*(\d{1,2}):(\d{2})$/);
            if (!start || !title || [...title].length > 256) throw new Error('Invalid performance');
            const [, year, month, day, hour, minute] = start;
            return {
                date: [year, month!.padStart(2, '0'), day!.padStart(2, '0')].join('-'),
                time: hour!.padStart(2, '0') + ':' + minute,
                title,
            };
        });
    });
    return {schedule: {shows}};
}
