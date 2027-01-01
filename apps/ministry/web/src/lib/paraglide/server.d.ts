import type { Locale } from "./runtime.js";
export declare function paraglideMiddleware<T>(
  request: Request,
  resolve: (context: { request: Request; locale: Locale }) => T | Promise<T>,
): Promise<T>;
