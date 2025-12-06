import matplotlib.pyplot as plt
import numpy as np

iq = np.fromfile("data/iq.iq", dtype="int16")
iq = iq[0:8000000]
iq = iq.astype("float32").view("complex64")
plt.plot(np.real(iq))
plt.plot(np.imag(iq))
plt.show()