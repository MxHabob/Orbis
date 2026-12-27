interface ParticipantInfo {
  name?: string;
  isLocal?: boolean;
}

const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

export function displayName(value?: string) {
  const name = value?.trim();
  return name && !uuid.test(name) ? name : undefined;
}

export function participantLabel(
  participant: ParticipantInfo | undefined,
  you: string,
  guest: string,
  localName?: string,
) {
  const name = displayName(participant?.name);
  if (!participant?.isLocal) return name || guest;

  const label = name || displayName(localName);
  return label ? `${label} (${you})` : you;
}
