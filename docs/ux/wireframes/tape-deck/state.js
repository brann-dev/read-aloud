// Shows the state and the theme named in the address, and nothing else.
// ?state=NAME keeps the elements whose data-show lists NAME; ?theme=dark|light overrides the system.
(function () {
  var root = document.documentElement;
  var asked = new URLSearchParams(location.search);
  var states = (root.dataset.states || '').split(' ');
  var state = states.indexOf(asked.get('state')) >= 0 ? asked.get('state') : states[0];
  var theme = asked.get('theme');

  root.dataset.state = state;
  if (theme === 'dark' || theme === 'light') root.dataset.theme = theme;

  document.addEventListener('DOMContentLoaded', function () {
    document.querySelectorAll('[data-show]').forEach(function (el) {
      if (el.dataset.show.split(' ').indexOf(state) < 0) el.remove();
    });
    // The whole text opens where the voice is.
    var spoken = document.querySelector('.whole [aria-current]');
    if (spoken) spoken.scrollIntoView({ block: 'center' });

    // A link to another state keeps the theme that was asked for.
    if (root.dataset.theme) {
      document.querySelectorAll('a[href*="state="]:not([href*="theme="])').forEach(function (a) {
        a.setAttribute('href', a.getAttribute('href') + '&theme=' + theme);
      });
    }
  });
})();
