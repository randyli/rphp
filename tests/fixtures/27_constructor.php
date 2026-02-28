<?php
// Test: Constructor
class Rectangle {
    public $width;
    public $height;

    public function __construct($w, $h) {
        $this->width = $w;
        $this->height = $h;
    }

    public function area() {
        return $this->width * $this->height;
    }
}

$r = new Rectangle(5, 10);
echo $r->area();
