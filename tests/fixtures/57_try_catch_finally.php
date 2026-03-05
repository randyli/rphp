<?php
// Finally always runs - with exception
try {
    throw new Exception("error");
} catch (Exception $e) {
    echo "caught";
} finally {
    echo "finally1";
}

// Finally always runs - without exception
try {
    echo "ok";
} catch (Exception $e) {
    echo "SHOULD_NOT_SEE";
} finally {
    echo "finally2";
}
