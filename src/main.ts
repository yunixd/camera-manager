import { getCurrentWindow } from '@tauri-apps/api/window';
import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';
import SettingsWindow from './lib/SettingsWindow.svelte';
import { applyAppearance, loadSettings } from './lib/settings';

applyAppearance(loadSettings().appearance);
const view = getCurrentWindow().label === 'settings' ? SettingsWindow : App;
mount(view, { target: document.getElementById('app')! });
