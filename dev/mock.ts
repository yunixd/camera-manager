// The window with made-up data, for working on the UI in a browser without a
// camera: run `mise exec -- npm run dev` and open /dev/mock.html
import { mockIPC } from '@tauri-apps/api/mocks';

const day = 24 * 60 * 60;
const now = Math.floor(Date.now() / 1000);
const history = [6102, 6210, 6213, 6390, 6480, 6568, 6571].map((count, i) => ({
  time: now - (6 - i) * 9 * day,
  count,
  model: 'Canon EOS Kiss X4',
}));

async function picture(id: number): Promise<ArrayBuffer> {
  const canvas = new OffscreenCanvas(160, 120);
  const c = canvas.getContext('2d')!;
  c.fillStyle = `hsl(${(id * 47) % 360} 35% 45%)`;
  c.fillRect(0, 7, 160, 106);
  return (await canvas.convertToBlob({ type: 'image/jpeg' })).arrayBuffer();
}

mockIPC(async (command, args) => {
  switch (command) {
    case 'attached_camera':
      return 'mock';
    case 'identify_camera':
      return history[0].model;
    case 'get_history':
      return history;
    case 'read_shutter':
      return {
        model: history[0].model,
        count: 6571,
        history,
        warning: null,
        battery: '75%',
        free: 12_300_000_000,
        total: 31_900_000_000,
      };
    case 'list_photos':
      return Array.from({ length: 805 }, (_, i) => ({
        id: i,
        name: `IMG_${String(i + 1).padStart(4, '0')}.${i % 9 ? 'JPG' : 'CR2'}`,
        size: 5_300_000,
      }));
    case 'preview':
      return picture((args as { id: number }).id);
    case 'thumbnail':
      return picture((args as { id: number }).id);
    case 'shooting_info':
      return { takenAt: '2026-12-30 19:32:07', aperture: 'f/3.5', shutterSpeed: '1/40 s', iso: 400, orientation: 1 };
    default:
      throw { kind: 'busy', message: 'The camera is in use by another process (mock)' };
  }
});

await import('../src/main');
