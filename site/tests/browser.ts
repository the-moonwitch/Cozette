import { chromium, type Browser, type Page } from "playwright";
import { serve } from "../scripts/serve.ts";

/** The built site in headless Chromium. Run `bun run build` first. */
export async function openSite(): Promise<{ page: Page; url: string; close(): Promise<void> }> {
  const server = serve(0);
  const browser: Browser = await chromium.launch();
  const page = await browser.newPage();
  await page.goto(server.url);
  return {
    page,
    url: server.url,
    async close() {
      await browser.close();
      await server.stop();
    },
  };
}
