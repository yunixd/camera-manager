const key = (model: string) => `camera-name:${model}`;

/** What the user calls this camera, or null. Records stay under the model name. */
export const loadName = (model: string) => localStorage.getItem(key(model));

export function storeName(model: string, name: string) {
  if (name.trim()) localStorage.setItem(key(model), name.trim());
  else localStorage.removeItem(key(model));
}
