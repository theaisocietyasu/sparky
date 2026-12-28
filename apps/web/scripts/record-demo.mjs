// Renders the Discord demo frame by frame and encodes it to public/demo with ffmpeg.
// Usage: CHROMIUM=/path/to/chrome node scripts/record-demo.mjs [ask|setup]
//
// we dont film the screen, we ask the page for one exact moment, take a picture, and go to the
// next one. slower than real time, but no frame is ever late or missing.
import { spawn } from "node:child_process";
import { rm } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { createServer } from "vite";

const FPS = 30;
const PORT = 5181;
const STAGE = { width: 1600, height: 1000 };

/** The file each video is written to, by the name src/demo/Player.tsx knows it under. */
const FILES = { ask: "sparky-demo", setup: "sparky-setup" };

const root = fileURLToPath(new URL("..", import.meta.url));
const video = process.argv[2] ?? "ask";
const output = `${root}public/demo/${FILES[video]}`;

const server = await createServer({ root, server: { host: "127.0.0.1", port: PORT }, logLevel: "error" });
await server.listen();
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
const page = await openDemo();
const length = await page.evaluate(() => window.demoLength);
await recordVideo();
await recordPoster();
await browser.close();
await server.close();

async function openDemo() {
  const page = await browser.newPage({ viewport: STAGE });
  await page.goto(`http://127.0.0.1:${PORT}/demo.html?video=${video}`, { waitUntil: "networkidle" });
  await page.waitForFunction(() => typeof window.seekDemo === "function");
  await page.evaluate(() => document.fonts.ready);
  return page;
}

async function recordVideo() {
  const encoder = startFfmpeg([
    "-f", "image2pipe", "-framerate", String(FPS), "-i", "-",
    "-c:v", "libx264", "-preset", "slow", "-crf", "22", "-pix_fmt", "yuv420p", "-movflags", "+faststart",
    `${output}.mp4`,
  ]);
  for (let frame = 0; frame < FPS * length; frame++) {
    await seek(frame / FPS);
    encoder.stdin.write(await page.screenshot({ type: "png" }));
  }
  encoder.stdin.end();
  await finished(encoder);
}

/** The last frame, shown before the video plays. */
async function recordPoster() {
  await seek(length);
  await page.screenshot({ path: `${output}.png` });
  await finished(startFfmpeg(["-i", `${output}.png`, "-q:v", "80", `${output}.webp`]));
  await rm(`${output}.png`);
}

function seek(time) {
  return page.evaluate((t) => window.seekDemo(t), time);
}

function startFfmpeg(args) {
  return spawn("ffmpeg", ["-y", "-loglevel", "error", ...args], { stdio: ["pipe", "inherit", "inherit"] });
}

function finished(child) {
  return new Promise((resolve) => child.on("close", resolve));
}
