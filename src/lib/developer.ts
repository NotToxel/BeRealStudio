// Set by the native launcher before Svelte reads any saved debug preferences.
export const isDev = import.meta.env.DEV && typeof window !== 'undefined'
  && (window as Window & { __STUDIO_DEVELOPER__?: boolean }).__STUDIO_DEVELOPER__ === true;
