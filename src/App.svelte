<script lang="ts">
  // Static scaffold for the foundation commit.
</script>

<div class="scaffold">
  <p class="wordmark">Marquee</p>
  <p class="eyebrow">Foundation build</p>
  <h1>The shell is warming up.</h1>
  <p class="copy">
    The Tauri window, design tokens and local fonts are in place. The Ember
    shell, Home and detail screens are wired in the next commits.
  </p>
</div>

<style>
  .scaffold {
    display: flex;
    flex-direction: column;
    justify-content: center;
    min-height: 100vh;
    padding: 64px;
    background:
      radial-gradient(720px 400px at 20% 20%, rgb(245 165 36 / 0.12), transparent 62%),
      var(--bg);
  }

  .wordmark {
    margin-bottom: 48px;
    color: var(--ink);
    font-family: var(--font-display);
    font-size: 24px;
    font-weight: 600;
  }

  .eyebrow {
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.16em;
  }

  h1 {
    max-width: 720px;
    margin: 12px 0 10px;
    font-family: var(--font-display);
    font-size: 56px;
    font-weight: 600;
    line-height: 1.02;
  }

  .copy {
    max-width: 520px;
    color: var(--ink-2);
    font-size: 15px;
    line-height: 1.65;
  }
</style>
