<?php
// Test complex string interpolation with {$var}

$name = "PHP";
echo "Language: {$name}";

$x = 42;
echo " value={$x}";

// Escaped dollar sign should not interpolate
echo " price=\$100";
