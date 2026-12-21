// Keep the deadline active while consuming the body, including stalled streams.
export async function fetchResource(
  url: string,
  type: 'json' | 'arrayBuffer' | 'image' | 'string' | undefined,
  owner: AbortSignal,
  timeoutMs = 8000,
) {
  const request = new AbortController();
  const cancel = () => request.abort();
  owner.throwIfAborted();
  owner.addEventListener('abort', cancel, { once: true });
  const timer = setTimeout(cancel, timeoutMs);
  try {
    const response = await fetch(url, { signal: request.signal });
    if (!response.ok) throw new Error('HTTP ' + response.status);
    if (type === 'json') return await response.json();
    if (type === 'image' || type === 'arrayBuffer') return await response.arrayBuffer();
    return await response.text();
  } finally {
    clearTimeout(timer);
    owner.removeEventListener('abort', cancel);
  }
}

// Native image loading keeps cross-origin portraits usable without CORS.
export function boundedImage(node: HTMLImageElement, src: string) {
  let timer: ReturnType<typeof setTimeout>;
  function stop() { clearTimeout(timer); }
  function update(url: string) {
    stop();
    if (/^https?:\/\//i.test(url) && !/^https?:\/\/asset\.localhost\//i.test(url)) {
      node.loading = 'eager';
      timer = setTimeout(() => {
        node.removeAttribute('src');
        node.dispatchEvent(new Event('error'));
      }, 8000);
    }
    node.src = url;
  }
  node.addEventListener('load', stop);
  node.addEventListener('error', stop);
  update(src);
  return { update, destroy() {
    stop();
    node.removeEventListener('load', stop);
    node.removeEventListener('error', stop);
    node.removeAttribute('src');
  }};
}
