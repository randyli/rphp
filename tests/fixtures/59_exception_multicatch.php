<?php
class TypeError extends Exception {
}

class ValueError extends Exception {
}

// Multiple catch blocks - first match wins
try {
    throw new TypeError("type error");
} catch (TypeError $e) {
    echo "TypeError";
} catch (Exception $e) {
    echo "SHOULD_NOT_SEE";
}

// Multi-catch with |
try {
    throw new ValueError("value error");
} catch (TypeError | ValueError $e) {
    echo $e->getMessage();
}
