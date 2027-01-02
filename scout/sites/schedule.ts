import type {Page} from 'playwright';
import type {Performance, RenderUpdate} from '../compiled_proto/scout';

async function monthRows(page: Page, year: number, month: number): Promise<Performance[]> {
    return page.locator(dayBlock).evaluateAll((days, {year, month}) => {
        const visible = (el: HTMLElement) => el.checkVisibility({opacityProperty: true, visibilityProperty: true});
        const field = (node: Element, selector: string, optional = false) => {
            const fields = [...node.querySelectorAll<HTMLElement>(selector)].filter(visible);
            if (optional && fields.length === 0) return '';
            if (fields.length !== 1) throw new Error('Missing or ambiguous field');
            return fields[0]!.innerText.trim().replace(/\s+/g, ' ');
        };
        const pad = (n: number) => String(n).padStart(2, '0');
        const shows: Performance[] = [];
        if (!days.length || days.length > 31) throw new Error('Invalid date count');
        for (const day of days) {
            const value = field(day, '.schedule-date');
            const date = [year, pad(month), pad(Number(value))].join('-');
            if (!/^\d{1,2}$/.test(value) || new Date(date).toISOString().slice(0, 10) !== date)
                throw new Error('Invalid date');
            const rows = [...day.querySelectorAll<HTMLElement>('.schedule-time')].filter(visible);
            if (!rows.length || shows.length + rows.length > 512) throw new Error('Invalid listing count');
            for (const row of rows) {
                const title = field(row, ':scope > strong');
                if (!title || [...title].length > 256) throw new Error('Invalid title');
                if (/^(休館日|休演日|休館|休演)$/.test(title)) continue;
                const hours = field(row, ':scope > .bold', true).normalize('NFKC');
                const start = hours.match(/(?:^|[|\s])開演\s*:?\s*(\d{1,2}):(\d{2})(?=$|[|\s])/);
                if (start && (Number(start[1]) > 23 || Number(start[2]) > 59))
                    throw new Error('Invalid start');
                const time = start ? pad(Number(start[1])) + ':' + start[2] : '';
                // The public cast line is plain text between the second and third
                // breaks. Never include the collapsible details or ticket links.
                let breaks = 0;
                let cast = '';
                for (const child of row.childNodes) {
                    if (child.nodeName === 'BR') breaks++;
                    if (breaks === 2 && child.nodeType === Node.TEXT_NODE) cast += child.textContent;
                }
                const performers = cast.split(/／|\[[^\]]+\]/).map(s => s.trim().replace(/\s+/g, ' '))
                    .filter(s => s && !/^(他|ほか|未定)$/.test(s));
                if (performers.length > 128 || performers.some(s => [...s].length > 256))
                    throw new Error('Invalid cast');
                shows.push({date, time, title, performers});
            }
        }
        return shows;
    }, {year, month});
}

const emptyMonth = '.schedule + .schedule-none:visible';
const dayBlock = '.schedule .schedule-block:visible';

export async function readSchedule(page: Page): Promise<RenderUpdate> {
    const block = page.locator('input[type=password]:visible, iframe[src*="captcha"]:visible')
        .or(page.getByText(/^(?:access denied|captcha|アクセス制限|ログインが必要です)$/i));
    // The browser context uses JST, including on UTC runners.
    const [year, month] = await page.evaluate(() => {
        const today = new Date();
        return [today.getFullYear(), today.getMonth() + 1] as const;
    });
    const shows: Performance[] = [];
    for (const offset of [0, 1]) {
        const y = year + (month + offset > 12 ? 1 : 0);
        const m = (month + offset - 1) % 12 + 1;
        const tab = page.locator(`.calendar-month a[data-y="${y}"][data-m="${m}"]:visible`);
        if (offset) {
            if (!await tab.count()) break;
            // Only the site's own in-page month switch. Wait for the old day
            // nodes to disappear so a delayed update cannot relabel last month's shows.
            const previous = await page.locator(dayBlock).first().elementHandles();
            await tab.click({timeout: 10_000});
            if (previous[0]) await previous[0].waitForElementState('hidden', {timeout: 30_000});
        }
        await page.locator(dayBlock).or(page.locator(emptyMonth)).or(block).first().waitFor({state: 'visible', timeout: 90_000});
        if (await block.count()) return {blocked: {}};
        if (await page.locator('.calendar-month a.active:visible').count() !== 1 ||
            !await tab.and(page.locator('.active')).count()) throw new Error('Wrong schedule month');
        const empty = await page.locator(emptyMonth).count();
        if (empty) {
            if (await page.locator(dayBlock).count() ||
                (await page.locator(emptyMonth).innerText()).trim() !== 'この月の公演はまだ登録されていません。')
                throw new Error('Ambiguous empty schedule');
            continue;
        }
        shows.push(...await monthRows(page, y, m));
        if (shows.length > 512) throw new Error('Too many shows');
    }
    return {schedule: {shows, confirmedEmpty: shows.length === 0}};
}
