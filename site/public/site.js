/* Omap site behaviour.
   Shared by every page: theme toggle, FAQ disclosure animation, scroll reveals.
   The support modal block at the end runs on the home page only. */
(function () {
  'use strict';

  var doc = document;
  var root = doc.documentElement;
  var THEME_KEY = 'omap-theme';
  var THEME_META = { light: '#f4f3ef', dark: '#0c0c0e' };
  var motionQuery = window.matchMedia ? window.matchMedia('(prefers-reduced-motion: reduce)') : null;

  function prefersReducedMotion() {
    return !!(motionQuery && motionQuery.matches);
  }

  /* ---------- theme toggle ---------- */
  var themeQuery = window.matchMedia ? window.matchMedia('(prefers-color-scheme: dark)') : null;
  var toggles = Array.prototype.slice.call(doc.querySelectorAll('[data-theme-toggle]'));
  var supportsLightDark = !!(window.CSS && CSS.supports && CSS.supports('color', 'light-dark(#fff, #000)'));

  function readTheme() {
    try {
      var value = window.localStorage.getItem(THEME_KEY);
      return value === 'light' || value === 'dark' ? value : null;
    } catch (error) {
      return null;
    }
  }
  function writeTheme(value) {
    try {
      if (value) window.localStorage.setItem(THEME_KEY, value);
      else window.localStorage.removeItem(THEME_KEY);
    } catch (error) {}
  }
  function systemTheme() {
    return themeQuery && themeQuery.matches ? 'dark' : 'light';
  }
  function renderedTheme() {
    var current = root.dataset.theme;
    return current === 'light' || current === 'dark' ? current : systemTheme();
  }
  function applyTheme(theme) {
    root.dataset.theme = theme;
    var meta = doc.querySelector('meta[name="theme-color"]');
    if (meta) meta.setAttribute('content', THEME_META[theme]);
    var label = theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme';
    toggles.forEach(function (button) { button.setAttribute('aria-label', label); });
  }

  if (supportsLightDark) {
    root.classList.remove('no-light-dark');
    applyTheme(readTheme() || systemTheme());
    toggles.forEach(function (button) {
      button.addEventListener('click', function () {
        var next = renderedTheme() === 'dark' ? 'light' : 'dark';
        // Two-state model from the dark-mode-toggle guidance: a choice that
        // matches the system preference hands control back to the system.
        writeTheme(next === systemTheme() ? null : next);
        applyTheme(next);
        button.classList.remove('is-swapping');
        void button.offsetWidth;
        button.classList.add('is-swapping');
      });
      button.addEventListener('animationend', function () {
        button.classList.remove('is-swapping');
      });
    });
    if (themeQuery) {
      var onSystemTheme = function () {
        if (!readTheme()) applyTheme(systemTheme());
      };
      if (themeQuery.addEventListener) themeQuery.addEventListener('change', onSystemTheme);
      else if (themeQuery.addListener) themeQuery.addListener(onSystemTheme);
    }
    window.addEventListener('storage', function (event) {
      if (event.key === THEME_KEY) applyTheme(readTheme() || systemTheme());
    });
  } else {
    root.classList.add('no-light-dark');
  }

  /* ---------- FAQ disclosures ----------
     Native <details> stays in charge. When motion is allowed, the summary
     click is intercepted and the answer wrapper animates its height and
     opacity; under reduced motion, or without this script, the browser
     toggles the item instantly. */
  var FAQ_MS = 320;

  Array.prototype.forEach.call(doc.querySelectorAll('.faq-item'), function (item) {
    var summary = item.querySelector('summary');
    var answer = item.querySelector('.faq-answer');
    if (!summary || !answer) return;

    var timer = null;
    var frame = null;
    var state = 'idle';

    function finish(open) {
      window.clearTimeout(timer);
      window.cancelAnimationFrame(frame);
      timer = null;
      frame = null;
      state = 'idle';
      item.classList.remove('is-closing');
      answer.style.height = '';
      answer.style.opacity = '';
      item.open = open;
    }

    summary.addEventListener('click', function (event) {
      if (prefersReducedMotion()) return;
      event.preventDefault();

      var startHeight = answer.getBoundingClientRect().height;
      // Target state: an opening item reverses to closing, a closing item
      // reverses to opening, and an idle item flips its native open state.
      var closing = state === 'opening' || (state === 'idle' && item.open);
      window.clearTimeout(timer);
      window.cancelAnimationFrame(frame);

      if (closing) {
        state = 'closing';
        item.classList.add('is-closing');
        answer.style.height = startHeight + 'px';
        answer.style.opacity = startHeight > 0 ? '1' : '0';
        void answer.offsetHeight;
        answer.style.height = '0px';
        answer.style.opacity = '0';
        timer = window.setTimeout(function () { finish(false); }, FAQ_MS);
      } else {
        state = 'opening';
        item.classList.remove('is-closing');
        item.open = true;
        answer.style.height = '0px';
        answer.style.opacity = '0';
        void answer.offsetHeight;
        // The answer lives in the details content slot, which Chromium only
        // starts rendering once the item opens. Waiting one frame gives that
        // newly rendered content a 0px before-change style, so the height and
        // opacity transitions actually run from the top.
        frame = window.requestAnimationFrame(function () {
          if (state !== 'opening') return;
          frame = null;
          if (startHeight > 0) {
            answer.style.height = startHeight + 'px';
            answer.style.opacity = '1';
            void answer.offsetHeight;
          }
          answer.style.height = answer.scrollHeight + 'px';
          answer.style.opacity = '1';
          timer = window.setTimeout(function () { finish(true); }, FAQ_MS);
        });
      }
    });

    // Programmatic opens (find in page, browser restore) never stay half drawn.
    item.addEventListener('toggle', function () {
      if (state === 'idle' && item.open) {
        answer.style.height = '';
        answer.style.opacity = '';
      }
    });
  });

  /* ---------- scroll reveals ----------
     Only below-the-fold elements marked .reveal are hidden, and only once
     this script is running and motion is welcome. The hero never carries
     .reveal, so first paint is never delayed. */
  var revealItems = Array.prototype.slice.call(doc.querySelectorAll('.reveal'));
  if (revealItems.length && 'IntersectionObserver' in window && !prefersReducedMotion()) {
    var viewportH = window.innerHeight || doc.documentElement.clientHeight;
    var pending = [];
    revealItems.forEach(function (el) {
      if (el.getBoundingClientRect().top < viewportH * 0.94) el.classList.add('is-in');
      else pending.push(el);
    });
    if (pending.length) {
      // Hide pending items instantly (no transition yet), then arm the
      // transitions after a style flush so nothing fades out on load.
      root.classList.add('reveal-ready');
      void root.offsetWidth;
      root.classList.add('reveals-armed');
      var observer = new IntersectionObserver(function (entries) {
        entries.forEach(function (entry) {
          if (!entry.isIntersecting) return;
          entry.target.classList.add('is-in');
          observer.unobserve(entry.target);
        });
      }, { rootMargin: '0px 0px -7% 0px', threshold: 0.06 });
      pending.forEach(function (el) { observer.observe(el); });
    }
  }

  /* ---------- platform detection: smart download + download page ----------
     Local checks only (no network, no storage). Runs before the modal
     wiring so a link that falls back to /download never opens the prompt. */
  function detectOs() {
    var uaData = navigator.userAgentData;
    var platform = String((uaData && uaData.platform) || navigator.platform || '');
    var ua = String(navigator.userAgent || '');
    var touchPoints = navigator.maxTouchPoints || 0;
    if (/Android|iPhone|iPad|iPod|Windows Phone/i.test(ua)) return 'other';
    if (/Windows/i.test(platform) || /Windows NT/i.test(ua)) return 'windows';
    if (/Mac/i.test(platform) || /Macintosh|Mac OS X/i.test(ua)) {
      // iPadOS asks for the desktop site and reports MacIntel with touch.
      return touchPoints > 1 ? 'other' : 'mac';
    }
    return 'other';
  }

  var detectedOs = detectOs();

  Array.prototype.forEach.call(doc.querySelectorAll('[data-smart-download]'), function (link) {
    var label = link.querySelector('[data-smart-download-label]');
    if (detectedOs === 'mac') {
      link.setAttribute('href', '/Omap-1.0.0.dmg');
      link.setAttribute('download', 'Omap-1.0.0.dmg');
      link.setAttribute('data-download-os', 'mac');
      if (label) label.textContent = 'Download for macOS';
    } else if (detectedOs === 'windows') {
      link.setAttribute('href', '/Omap-1.0.0-windows-x64.msi');
      link.setAttribute('download', 'Omap-1.0.0-windows-x64.msi');
      link.setAttribute('data-download-os', 'windows');
      if (label) label.textContent = 'Download for Windows';
    } else {
      // Unknown, mobile, or Linux: open the chooser without the donation prompt.
      link.setAttribute('href', '/download');
      link.removeAttribute('download');
      link.removeAttribute('data-download');
      link.removeAttribute('data-download-os');
      if (label) label.textContent = 'Choose your download';
    }
  });

  var downloadCards = Array.prototype.slice.call(doc.querySelectorAll('[data-download-card]'));
  if (downloadCards.length) {
    var recommendedCard = detectedOs === 'mac' ? 'mac' : (detectedOs === 'windows' ? 'windows-x64' : null);
    downloadCards.forEach(function (card) {
      card.classList.toggle('is-recommended', recommendedCard !== null && card.getAttribute('data-download-card') === recommendedCard);
    });
  }

  /* ---------- support modal (home page only) ----------
     All ids, data attributes, endpoints, and payment semantics are
     preserved from the original inline script. */
  var modal = doc.getElementById('donate-modal');
  if (!modal) return;

  var card = modal.querySelector('.modal__card');
  var steps = modal.querySelectorAll('[data-step]');
  var form = doc.getElementById('donate-form');
  var amountInput = doc.getElementById('donate-amount');
  var amountWrap = doc.getElementById('amount-wrap');
  var emailInput = doc.getElementById('donate-email');
  var emailWrap = doc.getElementById('email-wrap');
  var statusEl = doc.getElementById('donate-status');
  var submitBtn = doc.getElementById('donate-submit');
  var doneText = doc.getElementById('done-text');
  var presets = Array.prototype.slice.call(modal.querySelectorAll('.preset'));

  var MIN = 2;
  var MAX = 500;
  var API = '/api/coffee';
  var CLOSE_MS = 180;
  var busy = false;
  var closing = false;
  var lastFocus = null;
  var paystackLoader = null;
  var closeTimer = null;

  function setStatus(message, kind) {
    statusEl.textContent = message || '';
    statusEl.className = 'status' + (kind ? ' ' + kind : '');
  }
  function fmtUSD(value) {
    return '$' + Number(value).toLocaleString('en-US');
  }
  function clampAmount(raw) {
    var n = Number(raw);
    if (!isFinite(n)) return null;
    return Math.min(MAX, Math.max(MIN, Math.round(n)));
  }
  function updateAmountUI() {
    var raw = Number(amountInput.value);
    var rounded = isFinite(raw) ? Math.round(raw) : NaN;
    presets.forEach(function (button) {
      button.setAttribute('aria-pressed', String(Number(button.getAttribute('data-amount')) === rounded));
    });
    if (!busy) {
      submitBtn.textContent = (isFinite(rounded) && rounded >= MIN)
        ? 'Donate ' + fmtUSD(Math.min(MAX, rounded))
        : 'Donate';
    }
  }
  function setBusy(next) {
    busy = next;
    submitBtn.disabled = next;
    if (next) {
      submitBtn.textContent = 'Starting checkout...';
    } else {
      updateAmountUI();
    }
  }
  function showStep(name) {
    for (var i = 0; i < steps.length; i++) {
      steps[i].hidden = steps[i].getAttribute('data-step') !== name;
    }
    var labels = {
      download: 'Omap download',
      prompt: 'Support Omap',
      pay: 'Make a donation',
      done: 'Support Omap',
    };
    card.setAttribute('aria-label', labels[name] || 'Omap');
    var target = name === 'pay'
      ? amountInput
      : (name === 'download' ? card : modal.querySelector('[data-step="' + name + '"] .key'));
    if (target) {
      window.setTimeout(function () {
        try { target.focus(); } catch (e) {}
      }, 30);
    }
  }
  function showInstallOs(os) {
    var blocks = modal.querySelectorAll('[data-install-os]');
    for (var i = 0; i < blocks.length; i++) {
      blocks[i].hidden = blocks[i].getAttribute('data-install-os') !== os;
    }
  }
  function downloadOsFor(link) {
    var explicit = link.getAttribute('data-download-os');
    if (explicit === 'mac' || explicit === 'windows') return explicit;
    var href = link.getAttribute('href') || '';
    if (/\.dmg$/i.test(href) || /universal\.zip$/i.test(href)) return 'mac';
    if (/windows/i.test(href)) return 'windows';
    return detectedOs === 'windows' ? 'windows' : 'mac';
  }
  function setBackgroundInert(on) {
    var children = doc.body.children;
    for (var i = 0; i < children.length; i++) {
      var el = children[i];
      if (el === modal || el.tagName === 'SCRIPT' || el.tagName === 'STYLE') continue;
      if (on) el.setAttribute('inert', '');
      else el.removeAttribute('inert');
    }
  }
  function openModal(step, os) {
    var name = step === 'download' ? 'download' : (step === 'pay' ? 'pay' : 'prompt');
    if (name === 'download') showInstallOs(os === 'windows' ? 'windows' : 'mac');
    if (!modal.hidden && !closing) {
      showStep(name);
      return;
    }
    window.clearTimeout(closeTimer);
    closeTimer = null;
    closing = false;
    modal.classList.remove('is-closing');
    if (modal.hidden) {
      lastFocus = doc.activeElement;
      setStatus('');
      amountWrap.classList.remove('invalid');
      emailWrap.classList.remove('invalid');
      modal.hidden = false;
      setBackgroundInert(true);
      doc.documentElement.style.overflow = 'hidden';
      void modal.offsetWidth;
    }
    modal.classList.add('is-open');
    showStep(name);
  }
  function finishClose() {
    window.clearTimeout(closeTimer);
    closeTimer = null;
    closing = false;
    modal.hidden = true;
    modal.classList.remove('is-open', 'is-closing');
    doc.documentElement.style.overflow = '';
    setBackgroundInert(false);
    if (lastFocus && lastFocus.focus) {
      try { lastFocus.focus(); } catch (e) {}
    }
  }
  function closeModal() {
    if (modal.hidden || closing) return;
    if (prefersReducedMotion()) {
      finishClose();
      return;
    }
    closing = true;
    modal.classList.remove('is-open');
    modal.classList.add('is-closing');
    closeTimer = window.setTimeout(finishClose, CLOSE_MS);
  }

  amountInput.addEventListener('input', function () {
    amountWrap.classList.remove('invalid');
    updateAmountUI();
  });
  presets.forEach(function (button) {
    button.addEventListener('click', function () {
      amountInput.value = button.getAttribute('data-amount');
      amountWrap.classList.remove('invalid');
      updateAmountUI();
      amountInput.focus();
    });
  });
  emailInput.addEventListener('input', function () {
    emailWrap.classList.remove('invalid');
  });

  // Paystack's inline script is fetched only when someone actually donates.
  function loadPaystack() {
    if (window.PaystackPop) return Promise.resolve();
    if (!paystackLoader) {
      paystackLoader = new Promise(function (resolve, reject) {
        var script = doc.createElement('script');
        script.src = 'https://js.paystack.co/v2/inline.js';
        script.async = true;
        script.onload = function () {
          if (window.PaystackPop) resolve();
          else reject(new Error('Checkout could not load. Please try again.'));
        };
        script.onerror = function () {
          paystackLoader = null;
          reject(new Error('Checkout could not load. Check your connection and try again.'));
        };
        doc.head.appendChild(script);
      });
    }
    return paystackLoader;
  }
  function showDone(amount) {
    setBusy(false);
    doneText.textContent = fmtUSD(amount) + ' received. Your receipt is on its way to your email. Thank you for supporting Omap.';
    showStep('done');
  }

  form.addEventListener('submit', function (event) {
    event.preventDefault();
    if (busy) return;
    setStatus('');
    amountWrap.classList.remove('invalid');
    emailWrap.classList.remove('invalid');

    var amount = clampAmount(amountInput.value);
    if (amount === null) {
      amountWrap.classList.add('invalid');
      setStatus('Choose an amount from $2 to $500.', 'error');
      amountInput.focus();
      return;
    }
    amountInput.value = String(amount);
    updateAmountUI();

    var email = String(emailInput.value || '').trim();
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
      emailWrap.classList.add('invalid');
      setStatus('Add a valid email so your receipt can reach you.', 'error');
      emailInput.focus();
      return;
    }

    setBusy(true);
    setStatus('Starting checkout...');
    loadPaystack().then(function () {
      return fetch(API + '/init', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ amountUSD: amount, currency: 'USD', email: email })
      });
    }).then(function (response) {
      return response.json().catch(function () { return {}; }).then(function (data) {
        if (!response.ok || !data || !data.access_code) {
          throw new Error((data && data.error) || 'Checkout could not start. Please try again.');
        }
        return data;
      });
    }).then(function (data) {
      var reference = data.reference;
      if (data.currency === 'NGN' && data.amount) {
        setStatus('Paystack will charge \u20a6' + Number(data.amount).toLocaleString('en-NG') + ' in Naira, which is about ' + fmtUSD(amount) + '.');
      } else {
        setStatus('Opening secure Paystack checkout...');
      }
      try {
        var paystack = new window.PaystackPop();
        paystack.resumeTransaction(data.access_code, {
          onSuccess: function () {
            setStatus('Confirming your donation...');
            fetch(API + '/verify?reference=' + encodeURIComponent(reference), {
              headers: { 'Accept': 'application/json' }
            }).then(function (response) {
              return response.json();
            }).then(function (result) {
              if (result && result.verified === true) {
                showDone(amount);
              } else {
                setBusy(false);
                setStatus('Payment sent. If it has not confirmed yet, your Paystack receipt is your proof.', 'ok');
              }
            }).catch(function () {
              setBusy(false);
              setStatus('Payment sent, but confirmation could not finish. Your Paystack receipt is your proof.', 'ok');
            });
          },
          onCancel: function () {
            setBusy(false);
            setStatus('Checkout closed. No charge was made.');
          },
          onError: function () {
            setBusy(false);
            setStatus('Checkout could not finish. Please try again.', 'error');
          }
        });
      } catch (e) {
        setBusy(false);
        setStatus('Checkout could not start. Please try again.', 'error');
      }
    }).catch(function (error) {
      setBusy(false);
      var message = (error && error.message) ? error.message : 'Checkout could not start. Please try again.';
      if (/failed to fetch|networkerror|load failed/i.test(message)) {
        message = 'Checkout could not start. Check your connection and try again.';
      }
      setStatus(message, 'error');
    });
  });

  Array.prototype.forEach.call(doc.querySelectorAll('[data-donate-open]'), function (button) {
    button.addEventListener('click', function () {
      openModal('pay');
    });
  });

  // Starting an official download also opens the combined install and support prompt.
  Array.prototype.forEach.call(doc.querySelectorAll('[data-download], a[download][href^="/Omap-"]'), function (link) {
    link.addEventListener('click', function (event) {
      if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) {
        return;
      }
      var os = downloadOsFor(link);
      window.setTimeout(function () {
        if (modal.hidden) openModal('download', os);
      }, 300);
    });
  });

  modal.addEventListener('click', function (event) {
    var closer = event.target.closest ? event.target.closest('[data-donate-close]') : null;
    if (closer) {
      if (!busy) closeModal();
      return;
    }
    var payButton = event.target.closest ? event.target.closest('[data-go-pay]') : null;
    if (payButton) {
      showStep('pay');
    }
  });

  doc.addEventListener('keydown', function (event) {
    if (modal.hidden || closing) return;
    if (event.key === 'Escape' && !busy) {
      event.preventDefault();
      closeModal();
      return;
    }
    if (event.key === 'Tab') {
      // Only real controls inside the open step: SVG <use href> nodes and
      // hidden-step buttons must stay out of the loop.
      var focusable = Array.prototype.slice.call(
        card.querySelectorAll('button:not([disabled]), input:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])')
      ).filter(function (el) {
        return !el.closest('[hidden]') && el.getClientRects().length > 0;
      });
      if (!focusable.length) return;
      var first = focusable[0];
      var last = focusable[focusable.length - 1];
      if (event.shiftKey && (doc.activeElement === first || doc.activeElement === card)) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && doc.activeElement === last) {
        event.preventDefault();
        first.focus();
      } else if (!event.shiftKey && doc.activeElement === card) {
        event.preventDefault();
        first.focus();
      }
    }
  });

  if (location.hash === '#support') {
    openModal('pay');
  }

  updateAmountUI();
})();
