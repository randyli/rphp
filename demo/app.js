document.addEventListener("DOMContentLoaded", function() {
    // Counter
    var count = 0;
    var valEl = document.getElementById("counter-val");
    var btnInc = document.getElementById("btn-inc");
    var btnDec = document.getElementById("btn-dec");

    if (btnInc && btnDec && valEl) {
        btnInc.addEventListener("click", function() {
            count++;
            valEl.textContent = count;
        });
        btnDec.addEventListener("click", function() {
            count--;
            valEl.textContent = count;
        });
    }

    // Highlight current nav link
    var links = document.querySelectorAll(".nav-links a");
    var path = window.location.pathname;
    for (var i = 0; i < links.length; i++) {
        var href = links[i].getAttribute("href");
        if (path === href || (path === "/" && href === "/")) {
            links[i].style.color = "#f0f6fc";
        }
    }

    // Client-side clock
    var clockEl = document.getElementById("client-clock");
    if (clockEl) {
        setInterval(function() {
            clockEl.textContent = new Date().toLocaleTimeString();
        }, 1000);
        clockEl.textContent = new Date().toLocaleTimeString();
    }
});
