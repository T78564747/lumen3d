"""Regenerates the Cantera reference data for lumen-sim's `cantera_validation` tests.
Constant-volume, isothermal reactors integrated by Cantera (CVODES) at tight tolerances.
Run with a Python that has Cantera installed: python generate.py"""
import cantera as ct

R = ct.gas_constant  # J/(kmol K)

def run(phase, c0, times, out):
    gas = ct.Solution("mechanisms.yaml", phase)
    total = sum(c0.values())
    gas.TPX = 300.0, total * R * 300.0, c0  # ideal gas: pressure that gives these concentrations
    reactor = ct.IdealGasReactor(gas, energy="off", clone=False)
    net = ct.ReactorNet([reactor])
    net.rtol, net.atol = 1e-12, 1e-22
    with open(out, "w") as f:
        f.write("# t " + " ".join(gas.species_names) + f"  (Cantera {ct.__version__}, kmol/m^3)\n")
        for t in times:
            net.advance(t)
            f.write(f"{t:.17g} " + " ".join(f"{c:.17g}" for c in reactor.phase.concentrations) + "\n")

run("robertson", {"A": 1.0}, [1e-5 * 10 ** (k / 2) for k in range(0, 14)] + [40.0], "robertson.txt")
run("network", {"P": 1.0, "Q": 0.6}, [0.1 * k for k in range(1, 41)], "network.txt")
