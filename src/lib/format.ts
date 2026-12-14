/** A size in bytes as people read it: "840 KB", "12.4 MB", "412.0 GB", "1.8 TB" (the mod page's downloads, free space). */
export function bytes(n: number): string {
  const units: [number, string][] = [
    [1024 ** 4, 'TB'],
    [1024 ** 3, 'GB'],
    [1024 ** 2, 'MB'],
  ];
  for (const [size, unit] of units) if (n >= size) return `${(n / size).toFixed(1)} ${unit}`;
  return `${Math.max(1, Math.round(n / 1024))} KB`;
}

/** Characters Windows refuses in a folder name (the core checks names fully; this answers while typing). */
export const BAD_NAME = /[<>:"/\\|?*]/;
