export const WEEKDAYS = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (
    error &&
    typeof error === "object" &&
    "message" in error &&
    typeof (error as { message: unknown }).message === "string"
  ) {
    return (error as { message: string }).message;
  }
  return String(error);
}

export function formatMonthDay(date: string): string {
  const [, month, day] = date.split("-").map(Number);
  if (!month || !day) return date;
  return `${month} 月 ${day} 日`;
}

export function shortDate(date: string): string {
  return date.slice(5).replace("-", "/");
}

export function weekdayLabel(date: string): string {
  const parsed = new Date(`${date}T00:00:00`);
  return WEEKDAYS[parsed.getDay()] ?? "";
}

export function dayLabel(date: string): string {
  return `${formatMonthDay(date)} · ${weekdayLabel(date)}`;
}

export function formatSyncTime(raw: string): string {
  const date = new Date(raw);
  if (Number.isNaN(date.getTime())) return raw;
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

export function formatSyncBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
