// The window with made-up data, for working on the UI in a browser without a
// camera: run `mise exec -- npm run dev` and open /dev/mock.html
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';

// Open /dev/mock.html#settings to see the settings window
mockWindows(location.hash === '#settings' ? 'settings' : 'main');

const day = 24 * 60 * 60;
const now = Math.floor(Date.now() / 1000);
const history = [6102, 6210, 6213, 6390, 6480, 6568, 6571].map((count, i) => ({
  time: now - (6 - i) * 9 * day,
  count,
  model: 'Canon EOS Kiss X4',
}));

let owner = { name: '', artist: 'Sample Artist', copyright: '' };

mockIPC(async (command, args) => {
  // #busy: the camera cannot be opened. #fresh: nothing connected or recorded.
  if (location.hash === '#busy' && command === 'identify_camera') {
    throw { kind: 'busy', message: 'The camera is in use by another process (mock)' };
  }
  if (location.hash === '#fresh') {
    if (command === 'attached_camera') return null;
    if (command === 'get_history' || command === 'get_maintenance') return [];
  }
  switch (command) {
    case 'plugin:app|set_app_theme':
      return;
    case 'plugin:app|version':
      return '0.1.0';
    case 'attached_camera':
      return 'mock';
    case 'identify_camera':
      return history[0].model;
    case 'get_maintenance':
    case 'add_maintenance':
    case 'update_maintenance':
    case 'remove_maintenance':
      return [
        {
          id: 1,
          model: history[0].model,
          date: '2026-12-01',
          kind: 'Cleaning',
          note: '',
          count: 6390,
        },
      ];
    case 'get_history':
      return history;
    case 'read_owner':
      return owner;
    case 'write_owner': {
      const { change } = args as { change: Record<string, string | null> };
      const given = Object.entries(change).filter(([, value]) => value !== null);
      owner = { ...owner, ...Object.fromEntries(given) };
      return owner;
    }
    case 'read_shutter':
      return {
        model: history[0].model,
        serial: '••••4821',
        firmware: '1.0.9',
        count: 6571,
        history,
        warning: null,
        battery: '25%',
        lens: 'EF-S18-55mm f/3.5-5.6 IS',
        free: 2_300_000_000,
        total: 31_900_000_000,
        clock: { status: 'synced', drift: -125, message: null },
      };
    default:
      throw { kind: 'busy', message: 'The camera is in use by another process (mock)' };
  }
}, { shouldMockEvents: true });

await import('../src/main');
