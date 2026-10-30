export function formatObservationDate(value: unknown): string {
  if (typeof value !== "string" || value.trim() === "") {
    return "Time not available";
  }

  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return "Time not available";
  }

  return new Intl.DateTimeFormat("en", {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}
