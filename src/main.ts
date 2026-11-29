import './app.css';
import App from './App.svelte';

window.addEventListener('error', (event) => {
    if (event.message?.includes('ResizeObserver loop')) return;
    console.error('[Galleria Runtime Error]', event.error || event.message);
});

window.addEventListener('unhandledrejection', (event) => {
    console.error('[Galleria Unhandled Promise Rejection]', event.reason);
});

const app = new App({
    target: document.getElementById('app') as HTMLElement,
});

export default app;
