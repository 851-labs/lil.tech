const icons = {
  search: '<circle cx="10.6" cy="10.6" r="6.9"/><path d="m16 16 4.7 4.7"/>',
  close: '<path d="m6 6 12 12M6 18 18 6"/>',
  menu: '<path d="M3 6h18M3 12h18M3 18h14"/>',
  arrow: '<path d="M4 12h16m-6-6 6 6-6 6"/>',
  diagonal: '<path d="M5.5 18.5 18 6M6 6h12v12"/>',
  right: '<path d="m9 5 7 7-7 7"/>',
  down: '<path d="m6 9 6 6 6-6"/>',
  link: '<path d="m9.5 14.5 5-5m-3 7-2 2a4.25 4.25 0 0 1-6-6l3-3A4.2 4.2 0 0 1 11 8m2 8a4.2 4.2 0 0 0 4.5-1.5l3-3a4.25 4.25 0 0 0-6-6l-2 2"/>',
  copy: '<rect x="8" y="8" width="12.5" height="13" rx="2.5"/><path d="M5 16a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2"/>',
  tick: '<path d="m4 12 5 5 11-11"/>',
  pencil: '<path d="m4 16 12-12a2.8 2.8 0 0 1 4 4L8 20l-5 1 1-5Zm10-10 4 4"/>',
  text: '<path d="M13 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V10M13 3l7 7h-7V3ZM8 13h7m-7 4h5"/>',
  toc: '<path d="M8 6h13M8 12h9M8 18h12M3 6h.6M3 12h.6M3 18h.6"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  moon: '<path d="M20 14.3A8.5 8.5 0 0 1 9.7 4a8.6 8.6 0 1 0 10.3 10.3Z"/>',
  monitor: '<rect x="2" y="4" width="20" height="13" rx="2.4"/><path d="M12 17v3m-4 0h8"/>',
  github:
    '<path fill="currentColor" stroke="none" d="M12 .9a11.3 11.3 0 0 0-3.58 22c.58.1.78-.25.78-.55v-2.12c-3.13.68-3.8-1.33-3.8-1.33-.52-1.31-1.26-1.66-1.26-1.66-1.03-.7.08-.68.08-.68 1.12.08 1.72 1.15 1.72 1.15 1.01 1.74 2.65 1.24 3.3.94.1-.73.4-1.24.72-1.53-2.52-.29-5.17-1.26-5.17-5.6 0-1.23.44-2.24 1.15-3.03-.11-.28-.5-1.44.12-3.01 0 0 .95-.31 3.11 1.15 1.82-.5 3.83-.5 5.66 0 2.16-1.46 3.1-1.15 3.1-1.15.63 1.57.24 2.73.12 3a4.35 4.35 0 0 1 1.16 3.05c0 4.35-2.65 5.3-5.18 5.58.41.35.77 1.04.77 2.1v3.14c0 .3.21.66.79.55A11.29 11.29 0 0 0 12 .9Z"/>',
  terminal: '<path d="m4 6 6 6-6 6m9 0h7"/>',
  code: '<path d="m6 7-5 5 5 5m12-10 5 5-5 5M14 4l-4 16"/>',
  replay: '<path d="M4 4v6h6M4 10a8.2 8.2 0 1 1 .7 6"/>',
  hand: '<path d="M8 12V5a1.6 1.6 0 0 1 3.2 0v6-8a1.6 1.6 0 0 1 3.2 0v8-6a1.6 1.6 0 0 1 3.2 0v7-4a1.6 1.6 0 0 1 3.2 0v7c0 4-2.4 7-6.6 7-3.8 0-5.6-1.2-7-3.2l-4.7-6.6c-1-1.7.8-3.2 2.1-2.3L8 13Z"/>',
  box: '<path d="m12 2 9 5v10l-9 5-9-5V7l9-5Zm-9 5 9 5 9-5m-9 5v10M7.5 4.5l9 5"/>',
};
export function icon(name: keyof typeof icons, size = 16) {
  return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" focusable="false" aria-hidden="true">${icons[name]}</svg>`;
}
