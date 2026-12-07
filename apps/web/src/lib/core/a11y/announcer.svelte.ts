/**
 * WCAG 2.2 Status Message Announcer (4.1.3).
 * Pure semantic ARIA live-region announcements for external screen readers
 * (NVDA, Orca, VoiceOver). Completely decoupled from optional in-app TTS.
 */
class A11yAnnouncer {
  politeMessage = $state("");
  assertiveMessage = $state("");
  private seq = 0;

  announce(
    message: string,
    politeness: "polite" | "assertive" = "polite",
  ): void {
    const trimmed = message.trim();
    if (!trimmed) return;
    this.seq += 1;
    // Append zero-width non-breaking toggle so repeated identical announcements re-trigger screen readers
    const payload = this.seq % 2 === 0 ? trimmed : `${trimmed}\u200B`;
    if (politeness === "assertive") {
      this.assertiveMessage = payload;
    } else {
      this.politeMessage = payload;
    }
  }

  clear(): void {
    this.politeMessage = "";
    this.assertiveMessage = "";
  }
}

export const a11yAnnouncer = new A11yAnnouncer();
