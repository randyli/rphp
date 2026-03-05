<?php
// Basic try/catch with throw and getMessage()
try {
    echo "before";
    throw new Exception("something went wrong");
    echo "SHOULD_NOT_SEE";
} catch (Exception $e) {
    echo $e->getMessage();
}
echo "after";
